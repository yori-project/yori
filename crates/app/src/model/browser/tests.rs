use super::placement::{BesideOverlay, overlay_into_node};
use super::protocol::{FakeEngine, HelperMsg, HostMsg};
use super::proxy::{self, BrowserProxy, is_private_or_local};
use super::{BrowserId, normalise_address, strip_query_for_save, url_allowed};
use crate::model::layout::{Axis, Node, PaneId};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, TcpStream};
use std::thread;

#[test]
fn url_rules_allow_http_https_and_reject_dangerous_schemes() {
    assert!(url_allowed("about:blank"));
    assert!(url_allowed("https://example.com/path"));
    assert!(url_allowed("http://localhost:3000/app"));
    assert!(!url_allowed("file:///etc/passwd"));
    assert!(!url_allowed("chrome://settings"));
    assert!(!url_allowed("devtools://devtools"));
    assert!(!url_allowed("javascript:alert(1)"));

    assert_eq!(normalise_address("example.com"), Some("https://example.com".into()));
    assert_eq!(normalise_address("localhost:3000"), Some("http://localhost:3000".into()));
    assert_eq!(normalise_address("file:///tmp/x"), None);
    assert_eq!(strip_query_for_save("https://example.com/a?secret=1#frag"), "https://example.com/a");
}

#[test]
fn overlay_injects_browser_splits_without_mutating_terminal_tree() {
    let root = Node::Pane(PaneId(1));
    let overlays =
        [BesideOverlay { id: BrowserId(10), pane: PaneId(99), anchor: PaneId(1), axis: Axis::Right, ratio: 0.5 }];
    let (tree, placed) = overlay_into_node(root, &overlays);
    assert_eq!(placed, [BrowserId(10)]);
    assert_eq!(tree.panes(), [PaneId(1), PaneId(99)]);
}

#[test]
fn fake_engine_handles_create_navigate_close() {
    let mut eng = FakeEngine::default();
    let evs = eng.handle(HostMsg::Create {
        id: 1,
        url: "https://example.com".into(),
        width: 800,
        height: 600,
        scale: 2.0,
        profile: "browse".into(),
        locked_origin: None,
    });
    assert!(matches!(evs.as_slice(), [HelperMsg::State { id: 1, .. }]));
    let closed = eng.handle(HostMsg::Close { id: 1 });
    assert_eq!(closed, [HelperMsg::Closed { id: 1 }]);
}

#[test]
fn proxy_preserves_preview_host_and_blocks_private_targets() {
    let backend = TcpListener::bind("127.0.0.1:0").unwrap();
    let b_port = backend.local_addr().unwrap().port();
    thread::spawn(move || {
        for mut s in backend.incoming().flatten() {
            let mut raw = Vec::new();
            let mut chunk = [0u8; 512];
            while !raw.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = s.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break;
                }
                raw.extend_from_slice(&chunk[..n]);
            }
            let req = String::from_utf8_lossy(&raw);
            let host = req.lines().find(|l| l.to_ascii_lowercase().starts_with("host:")).unwrap_or("").trim();
            let body = format!("saw={host}");
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        }
    });

    let proxy = BrowserProxy::start().unwrap();
    proxy.set_preview(3000, b_port);

    let mut c = TcpStream::connect(proxy.addr).unwrap();
    c.write_all(b"GET http://localhost:3000/ HTTP/1.1\r\nHost: localhost:3000\r\nConnection: close\r\n\r\n").unwrap();
    let _ = c.shutdown(std::net::Shutdown::Write);
    let mut resp = String::new();
    c.read_to_string(&mut resp).unwrap();
    assert!(resp.contains("200 OK") && resp.contains("saw=Host: localhost:3000"), "{resp}");

    let mut blocked = TcpStream::connect(proxy.addr).unwrap();
    blocked.write_all(b"CONNECT 192.168.1.1:80 HTTP/1.1\r\nHost: 192.168.1.1:80\r\n\r\n").unwrap();
    let _ = blocked.shutdown(std::net::Shutdown::Write);
    let mut bresp = String::new();
    blocked.read_to_string(&mut bresp).unwrap();
    assert!(bresp.contains("403 Forbidden"), "{bresp}");

    assert!(is_private_or_local(IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1))));
    assert!(is_private_or_local(IpAddr::V6(Ipv6Addr::LOCALHOST)));
    assert!(!is_private_or_local(IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))));
}

#[test]
fn proxy_tailscale_allowlist_isolates_and_revokes() {
    let proxy = BrowserProxy::start().unwrap();
    let echo = TcpListener::bind("127.0.0.1:0").unwrap();
    let echo_port = echo.local_addr().unwrap().port();
    proxy.allow_host("127.0.0.1".into(), echo_port);
    let mut loopback_conn = TcpStream::connect(proxy.addr).unwrap();
    write!(loopback_conn, "CONNECT 127.0.0.1:{echo_port} HTTP/1.1\r\nHost: 127.0.0.1:{echo_port}\r\n\r\n").unwrap();
    let _ = loopback_conn.shutdown(std::net::Shutdown::Write);
    let mut lresp = String::new();
    loopback_conn.read_to_string(&mut lresp).unwrap();
    assert!(lresp.contains("403 Forbidden"), "loopback must remain blocked even when allowlisted: {lresp}");

    // Authorized Tailscale CGNAT & ULA endpoints pass HTTPS CONNECT on the personal proxy,
    // fail on plain HTTP, fail on a separate agent proxy, and fail after revocation.
    let agent_proxy = BrowserProxy::start().unwrap();
    proxy.allow_host("100.64.0.42".into(), 7443);
    proxy.allow_host("[fd7a:115c:a1e0::1]".into(), 7443);
    assert!(proxy::resolve_target("100.64.0.42", 7443, &proxy.routes, &proxy.allowed, true).is_ok());
    assert!(proxy::resolve_target("100.64.0.42", 7443, &proxy.routes, &proxy.allowed, false).is_err());
    assert!(proxy::resolve_target("100.64.0.42", 7443, &agent_proxy.routes, &agent_proxy.allowed, true).is_err());
    assert!(proxy::resolve_target("fd7a:115c:a1e0::1", 7443, &proxy.routes, &proxy.allowed, true).is_ok());

    // Non-Tailscale ULA and LAN stay blocked even if allowlisted.
    proxy.allow_host("192.168.1.50".into(), 7443);
    proxy.allow_host("169.254.169.254".into(), 80);
    proxy.allow_host("fd00::1".into(), 7443);
    assert!(proxy::resolve_target("192.168.1.50", 7443, &proxy.routes, &proxy.allowed, true).is_err());
    assert!(proxy::resolve_target("169.254.169.254", 80, &proxy.routes, &proxy.allowed, true).is_err());
    assert!(proxy::resolve_target("fd00::1", 7443, &proxy.routes, &proxy.allowed, true).is_err());

    proxy.clear_allowed_host("100.64.0.42", 7443);
    assert!(proxy::resolve_target("100.64.0.42", 7443, &proxy.routes, &proxy.allowed, true).is_err());
}
