//! App-side HTTP + WebSocket proxy for Browser panes (Gate M8g, Q4).
//!
//! 1. Keeps Preview origins intact: `http://localhost:<remote_port>` routes to
//!    the remapped local `yori forward` port while preserving `Host` and
//!    `Origin` (so OAuth callbacks, CORS and Vite/Next HMR keep working).
//! 2. Blocks unrelated host loopback, RFC1918 LAN, Tailscale CGNAT, link-local
//!    and cloud metadata addresses post-DNS.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{Arc, RwLock};
use std::thread;

/// Shared preview route table: `(remote_port) -> local backend SocketAddr`.
pub type PreviewRoutes = Arc<RwLock<HashMap<u16, SocketAddr>>>;

/// Running loopback HTTP + WebSocket proxy for `yori-browser`.
pub struct BrowserProxy {
    /// Local address (`127.0.0.1:<port>`) passed to `--yori-proxy=http://...`.
    pub addr: SocketAddr,
    /// Dynamic preview route table updated as Preview panes open/close.
    pub routes: PreviewRoutes,
}

impl BrowserProxy {
    /// Start listening on an ephemeral loopback port in a background thread.
    pub fn start() -> std::io::Result<BrowserProxy> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let routes: PreviewRoutes = Arc::new(RwLock::new(HashMap::new()));
        let r = routes.clone();
        thread::Builder::new().name("yori-browser-proxy".into()).spawn(move || {
            for stream in listener.incoming().flatten() {
                let routes = r.clone();
                thread::spawn(move || handle_client(stream, &routes));
            }
        })?;
        Ok(BrowserProxy { addr, routes })
    }

    /// Map `http://localhost:<virtual_port>` to `127.0.0.1:<local_port>`.
    pub fn set_preview(&self, virtual_port: u16, local_port: u16) {
        if let Ok(mut map) = self.routes.write() {
            map.insert(virtual_port, SocketAddr::from(([127, 0, 0, 1], local_port)));
        }
    }

    /// Remove a preview mapping.
    pub fn clear_preview(&self, virtual_port: u16) {
        if let Ok(mut map) = self.routes.write() {
            map.remove(&virtual_port);
        }
    }

    /// URL passed to `yori-browser --yori-proxy=...`.
    pub fn proxy_url(&self) -> String {
        format!("http://{}", self.addr)
    }
}

/// Whether `ip` is loopback, private LAN, CGNAT/Tailscale, link-local or metadata.
pub fn is_private_or_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_private_v4(v4),
        IpAddr::V6(v6) => is_private_v6(v6),
    }
}

fn is_private_v4(v4: std::net::Ipv4Addr) -> bool {
    let [a, b, ..] = v4.octets();
    let cgnat = a == 100 && (b & 0b1100_0000) == 64;
    v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_broadcast()
        || v4.is_unspecified()
        || v4.is_multicast()
        || cgnat
}

fn is_private_v6(v6: std::net::Ipv6Addr) -> bool {
    if let Some(v4) = v6.to_ipv4_mapped() {
        return is_private_v4(v4);
    }
    v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() || v6.is_unique_local() || v6.is_unicast_link_local()
}

fn resolve_target(host: &str, port: u16, routes: &PreviewRoutes) -> Result<SocketAddr, &'static str> {
    let is_loopback_name = host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1";
    if is_loopback_name
        && let Ok(map) = routes.read()
        && let Some(dest) = map.get(&port).copied()
    {
        return Ok(dest);
    }
    let addrs: Vec<SocketAddr> = (host, port).to_socket_addrs().map_err(|_| "dns failed")?.collect();
    if addrs.is_empty() {
        return Err("no addresses");
    }
    if addrs.iter().any(|a| is_private_or_local(a.ip())) {
        return Err("blocked: private or local address");
    }
    Ok(addrs[0])
}

fn parse_host_port(authority: &str, default_port: u16) -> Option<(String, u16)> {
    let auth = authority.trim();
    if let Some(rest) = auth.strip_prefix('[') {
        let (ip, tail) = rest.split_once(']')?;
        let port = tail.strip_prefix(':').map(|p| p.parse().ok()).unwrap_or(Some(default_port))?;
        Some((ip.to_string(), port))
    } else if let Some((h, p)) = auth.rsplit_once(':') {
        Some((h.to_string(), p.parse().ok()?))
    } else {
        Some((auth.to_string(), default_port))
    }
}

fn handle_client(mut client: TcpStream, routes: &PreviewRoutes) {
    let Ok(cloned) = client.try_clone() else { return };
    let mut reader = BufReader::new(cloned);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 3 {
        return;
    }
    let (method, target, version) = (parts[0], parts[1], parts[2]);
    let (headers, host_hdr) = read_headers(&mut reader);

    if method.eq_ignore_ascii_case("CONNECT") {
        handle_connect(client, target, routes);
        return;
    }

    let Some((host, port, path)) = parse_http_target(target, &host_hdr) else {
        let _ = client.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
        return;
    };
    let dest = match resolve_target(&host, port, routes) {
        Ok(d) => d,
        Err(why) => {
            let _ = write!(client, "HTTP/1.1 403 Forbidden\r\nContent-Length: {}\r\n\r\n{why}", why.len());
            return;
        }
    };
    let Ok(mut upstream) = TcpStream::connect(dest) else {
        let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n");
        return;
    };
    let _ = write!(upstream, "{method} {path} {version}\r\n");
    for h in &headers {
        let _ = upstream.write_all(h.as_bytes());
    }
    let _ = upstream.write_all(b"\r\n");
    let buffered = reader.buffer().to_vec();
    if !buffered.is_empty() {
        let _ = upstream.write_all(&buffered);
    }
    let _ = upstream.flush();
    tunnel(client, upstream);
}

fn read_headers(reader: &mut BufReader<TcpStream>) -> (Vec<String>, String) {
    let mut headers = Vec::new();
    let mut host_hdr = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("host") {
                host_hdr = v.trim().to_string();
            }
            if !k.eq_ignore_ascii_case("proxy-connection") {
                headers.push(line);
            }
        }
    }
    (headers, host_hdr)
}

fn parse_http_target(target: &str, host_hdr: &str) -> Option<(String, u16, String)> {
    if let Some(rest) = target.strip_prefix("http://") {
        let (auth, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let (h, p) = parse_host_port(auth, 80)?;
        Some((h, p, path.to_string()))
    } else {
        let (h, p) = parse_host_port(host_hdr, 80)?;
        Some((h, p, target.to_string()))
    }
}

fn handle_connect(mut client: TcpStream, target: &str, routes: &PreviewRoutes) {
    let Some((h, p)) = parse_host_port(target, 443) else {
        let _ = client.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
        return;
    };
    match resolve_target(&h, p, routes) {
        Ok(dest) => match TcpStream::connect(dest) {
            Ok(upstream) => {
                let _ = client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n");
                tunnel(client, upstream);
            }
            Err(_) => {
                let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n");
            }
        },
        Err(why) => {
            let _ = write!(client, "HTTP/1.1 403 Forbidden\r\nContent-Length: {}\r\n\r\n{why}", why.len());
        }
    }
}

fn tunnel(mut a: TcpStream, mut b: TcpStream) {
    let (Ok(mut a2), Ok(mut b2)) = (a.try_clone(), b.try_clone()) else { return };
    let t = thread::spawn(move || {
        let _ = std::io::copy(&mut a2, &mut b2);
        let _ = b2.shutdown(std::net::Shutdown::Write);
    });
    let _ = std::io::copy(&mut b, &mut a);
    let _ = a.shutdown(std::net::Shutdown::Write);
    let _ = t.join();
}
