//! App-side HTTP + WebSocket proxy for Browser panes (Gate M8g, Q4).
//!
//! 1. Keeps Preview origins intact: `http://localhost:<remote_port>` routes to
//!    the remapped local `yori forward` port while preserving `Host` and
//!    `Origin` (so OAuth callbacks, CORS and Vite/Next HMR keep working).
//! 2. Allows developer traffic to `localhost`, LAN (`10/8`, `172.16/12`,
//!    `192.168/16`, IPv6 ULA), Tailscale (`100.64/10`, `fd7a:115c:a1e0::/48`),
//!    and public hosts for collaborative dev and preview workflows.
//! 3. Blocks link-local / cloud metadata (`169.254/16`, `fe80::/10`),
//!    unspecified/broadcast/multicast addresses, and Yori's own internal
//!    loopback ports (proxy listen port and Agent CDP port).
//! 4. Tracks live Remote Desktop HTTPS `CONNECT` tunnels so revoking a host
//!    immediately tears down active streams.

use super::manifest::is_local_host;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;

/// Shared preview route table: `(remote_port) -> local backend SocketAddr`.
pub type PreviewRoutes = Arc<RwLock<HashMap<u16, SocketAddr>>>;
/// Explicitly tracked Remote Desktop `(canonical_host, port)` endpoints.
pub type AllowedHosts = Arc<RwLock<HashSet<(String, u16)>>>;
/// Internal Yori loopback ports that browser pages may never connect to.
pub type BlockedLoopbackPorts = Arc<RwLock<HashSet<u16>>>;
type LiveTunnels = Arc<Mutex<HashMap<(String, u16), HashMap<u64, (TcpStream, TcpStream)>>>>;

static NEXT_TUNNEL_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
struct ProxyState {
    routes: PreviewRoutes,
    allowed: AllowedHosts,
    blocked_loopback: BlockedLoopbackPorts,
    public_blocked: Arc<AtomicBool>,
    live: LiveTunnels,
}

/// Running loopback HTTP + WebSocket proxy for one `yori-browser` helper.
pub struct BrowserProxy {
    /// Local address (`127.0.0.1:<port>`) passed to `--yori-proxy=http://...`.
    pub addr: SocketAddr,
    /// Dynamic preview route table updated as Preview panes open/close.
    pub routes: PreviewRoutes,
    /// Tracked remote-desktop hosts whose live tunnels are torn down on revoke.
    pub allowed: AllowedHosts,
    /// Loopback ports reserved by Yori itself (proxy port, Agent CDP port).
    pub blocked_loopback: BlockedLoopbackPorts,
    public_blocked: Arc<AtomicBool>,
    live: LiveTunnels,
}

impl BrowserProxy {
    /// Start listening on an ephemeral loopback port in a background thread.
    pub fn start() -> std::io::Result<BrowserProxy> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let routes: PreviewRoutes = Arc::new(RwLock::new(HashMap::new()));
        let allowed: AllowedHosts = Arc::new(RwLock::new(HashSet::new()));
        let blocked_loopback: BlockedLoopbackPorts = Arc::new(RwLock::new(HashSet::from([addr.port()])));
        let public_blocked = Arc::new(AtomicBool::new(false));
        let live: LiveTunnels = Arc::new(Mutex::new(HashMap::new()));
        let state = ProxyState {
            routes: routes.clone(),
            allowed: allowed.clone(),
            blocked_loopback: blocked_loopback.clone(),
            public_blocked: public_blocked.clone(),
            live: live.clone(),
        };
        thread::Builder::new().name("yori-browser-proxy".into()).spawn(move || {
            for stream in listener.incoming().flatten() {
                let st = state.clone();
                thread::spawn(move || handle_client(stream, &st));
            }
        })?;
        Ok(BrowserProxy { addr, routes, allowed, blocked_loopback, public_blocked, live })
    }

    /// Block all non-loopback hosts once the browser runtime passes its expiry grace period (Q5).
    pub fn set_public_blocked(&self, blocked: bool) {
        self.public_blocked.store(blocked, Ordering::Relaxed);
    }

    /// Prevent browser pages from connecting to an internal Yori loopback `port`.
    pub fn block_loopback_port(&self, port: u16) {
        if let Ok(mut set) = self.blocked_loopback.write() {
            set.insert(port);
        }
    }

    /// Release a previously blocked internal loopback `port` (never unblocks the proxy port).
    pub fn unblock_loopback_port(&self, port: u16) {
        if port == self.addr.port() {
            return;
        }
        if let Ok(mut set) = self.blocked_loopback.write() {
            set.remove(&port);
        }
    }

    /// Track a Remote Desktop `(host, port)` endpoint so its tunnels tear down on revoke.
    pub fn allow_host(&self, host: String, port: u16) {
        if let Ok(mut set) = self.allowed.write() {
            set.insert((canonical_host(&host), port));
        }
    }

    /// Revoke a tracked `(host, port)` and shut down any live tunnels to it.
    pub fn clear_allowed_host(&self, host: &str, port: u16) {
        let key = (canonical_host(host), port);
        if let Ok(mut set) = self.allowed.write() {
            set.remove(&key);
        }
        if let Ok(mut map) = self.live.lock()
            && let Some(tunnels) = map.remove(&key)
        {
            for (_, (client, upstream)) in tunnels {
                let _ = client.shutdown(Shutdown::Both);
                let _ = upstream.shutdown(Shutdown::Both);
            }
        }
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

/// Canonical lowercase host key with IPv6 brackets stripped.
pub fn canonical_host(host: &str) -> String {
    host.trim().trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase()
}

/// Whether `ip` is link-local/cloud metadata, unspecified, broadcast, or multicast.
pub fn is_blocked_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_v4(v4),
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .map_or_else(|| v6.is_unspecified() || v6.is_multicast() || v6.is_unicast_link_local(), is_blocked_v4),
    }
}

fn is_blocked_v4(v4: Ipv4Addr) -> bool {
    v4.is_link_local() || v4.is_broadcast() || v4.is_unspecified() || v4.is_multicast()
}

fn is_loopback_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback(),
        IpAddr::V6(v6) => v6.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback()) || v6.is_loopback(),
    }
}

#[cfg(test)]
pub(super) fn resolve_target(
    host: &str,
    port: u16,
    routes: &PreviewRoutes,
    blocked_loopback: &BlockedLoopbackPorts,
) -> Result<SocketAddr, &'static str> {
    resolve_target_with_policy(host, port, routes, blocked_loopback, false)
}

pub(super) fn resolve_target_with_policy(
    host: &str,
    port: u16,
    routes: &PreviewRoutes,
    blocked_loopback: &BlockedLoopbackPorts,
    public_blocked: bool,
) -> Result<SocketAddr, &'static str> {
    let clean = canonical_host(host);
    if let Some(dest) = preview_route(&clean, port, routes) {
        return Ok(dest);
    }
    if public_blocked && !is_local_host(&clean) {
        return Err("blocked: browser runtime expired (update Yori to browse public sites)");
    }
    let addrs: Vec<SocketAddr> = (clean.as_str(), port).to_socket_addrs().map_err(|_| "dns failed")?.collect();
    if addrs.is_empty() {
        return Err("no addresses");
    }
    if public_blocked && !addrs.iter().all(|a| is_loopback_ip(a.ip())) {
        return Err("blocked: browser runtime expired (update Yori to browse public sites)");
    }
    check_resolved_addrs(&addrs, port, blocked_loopback)
}

fn preview_route(clean: &str, port: u16, routes: &PreviewRoutes) -> Option<SocketAddr> {
    let is_loopback_name = matches!(clean, "localhost" | "127.0.0.1" | "::1");
    if !is_loopback_name {
        return None;
    }
    routes.read().ok()?.get(&port).copied()
}

fn check_resolved_addrs(
    addrs: &[SocketAddr],
    port: u16,
    blocked_loopback: &BlockedLoopbackPorts,
) -> Result<SocketAddr, &'static str> {
    if addrs.iter().any(|a| is_blocked_address(a.ip())) {
        return Err("blocked: link-local or metadata address");
    }
    let internal_port = blocked_loopback.read().is_ok_and(|set| set.contains(&port));
    if internal_port && addrs.iter().any(|a| is_loopback_ip(a.ip())) {
        return Err("blocked: internal Yori port");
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

fn handle_client(mut client: TcpStream, state: &ProxyState) {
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
        handle_connect(client, target, state);
        return;
    }

    let Some((host, port, path)) = parse_http_target(target, &host_hdr) else {
        let _ = client.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
        return;
    };
    let dest = match resolve_target_with_policy(
        &host,
        port,
        &state.routes,
        &state.blocked_loopback,
        state.public_blocked.load(Ordering::Relaxed),
    ) {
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

fn handle_connect(mut client: TcpStream, target: &str, state: &ProxyState) {
    let Some((h, p)) = parse_host_port(target, 443) else {
        let _ = client.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
        return;
    };
    match resolve_target_with_policy(
        &h,
        p,
        &state.routes,
        &state.blocked_loopback,
        state.public_blocked.load(Ordering::Relaxed),
    ) {
        Ok(dest) => match TcpStream::connect(dest) {
            Ok(upstream) => {
                let key = (canonical_host(&h), p);
                let token = state
                    .allowed
                    .read()
                    .ok()
                    .is_some_and(|set| set.contains(&key))
                    .then(|| register_live(&state.live, &key, &client, &upstream))
                    .flatten();
                let _ = client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n");
                tunnel(client, upstream);
                if let Some(id) = token {
                    unregister_live(&state.live, &key, id);
                }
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

fn register_live(live: &LiveTunnels, key: &(String, u16), a: &TcpStream, b: &TcpStream) -> Option<u64> {
    let (Ok(c), Ok(u)) = (a.try_clone(), b.try_clone()) else { return None };
    let id = NEXT_TUNNEL_ID.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut map) = live.lock() {
        map.entry(key.clone()).or_default().insert(id, (c, u));
    }
    Some(id)
}

fn unregister_live(live: &LiveTunnels, key: &(String, u16), id: u64) {
    if let Ok(mut map) = live.lock()
        && let Some(tunnels) = map.get_mut(key)
    {
        tunnels.remove(&id);
        if tunnels.is_empty() {
            map.remove(key);
        }
    }
}

fn tunnel(mut a: TcpStream, mut b: TcpStream) {
    let (Ok(mut a2), Ok(mut b2)) = (a.try_clone(), b.try_clone()) else { return };
    let t = thread::spawn(move || {
        let _ = std::io::copy(&mut a2, &mut b2);
        let _ = b2.shutdown(Shutdown::Write);
    });
    let _ = std::io::copy(&mut b, &mut a);
    let _ = a.shutdown(Shutdown::Write);
    let _ = t.join();
}
