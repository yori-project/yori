//! A link to a machine's own loopback (`http://localhost:3000/docs`),
//! which on another machine's pane leads to that machine's server, not
//! this device's: opened through a forward of its port, everything but
//! the port kept as written.

/// The hosts that name a machine's own loopback, as a link writes them.
const LOOPBACK_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// A link whose host is its machine's loopback, split where its port goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopbackLink {
    /// Up to the port: `http://localhost`, its user too if it names one.
    before: String,
    /// The port it names, or its scheme's (80, 443) when it names none.
    port: u16,
    /// After the port: the path, the query and the fragment, as written.
    after: String,
}

impl LoopbackLink {
    /// `target` as a link to its machine's loopback over HTTP or HTTPS;
    /// `None` for any other link.
    pub fn parse(target: &str) -> Option<LoopbackLink> {
        let (scheme, rest) = target.split_once("://")?;
        let default = default_port(scheme)?;
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, after) = rest.split_at(end);
        let host_and_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
        let (host, port) = split_port(host_and_port)?;
        if !LOOPBACK_HOSTS.iter().any(|h| h.eq_ignore_ascii_case(host)) {
            return None;
        }
        let before_len = scheme.len() + "://".len() + authority.len() - host_and_port.len() + host.len();
        let port = port.unwrap_or(default);
        Some(LoopbackLink { before: target[..before_len].to_string(), port, after: after.to_string() })
    }

    /// The port on the machine it leads to.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The link at `local` on this device's loopback: the forward of its
    /// port.
    pub fn through(&self, local: u16) -> String {
        format!("{}:{local}{}", self.before, self.after)
    }
}

/// The port `scheme` means when a link names none: a browser's, for HTTP
/// and HTTPS only.
fn default_port(scheme: &str) -> Option<u16> {
    match scheme.to_ascii_lowercase().as_str() {
        "http" => Some(80),
        "https" => Some(443),
        _ => None,
    }
}

/// `host[:port]` as its host and its port, if it names one; `None` for a
/// port that isn't a number from 1 to 65535.
fn split_port(host_and_port: &str) -> Option<(&str, Option<u16>)> {
    // An IPv6 host is in brackets, its colons inside them.
    let colon = match host_and_port.rfind(']') {
        Some(close) => host_and_port[close..].find(':').map(|i| close + i),
        None => host_and_port.rfind(':'),
    };
    let Some(colon) = colon else { return Some((host_and_port, None)) };
    let (host, port) = (&host_and_port[..colon], &host_and_port[colon + 1..]);
    let port = port.parse::<u16>().ok().filter(|p| *p != 0)?;
    Some((host, Some(port)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_the_loopback_opens_at_the_forward_with_everything_else_kept() {
        let link = LoopbackLink::parse("http://localhost:3000/guide/start?lang=en#top").unwrap();
        assert_eq!(link.port(), 3000);
        assert_eq!(link.through(3001), "http://localhost:3001/guide/start?lang=en#top");
        let link = LoopbackLink::parse("https://127.0.0.1:8443").unwrap();
        assert_eq!((link.port(), link.through(8443)), (8443, "https://127.0.0.1:8443".to_string()));
        let link = LoopbackLink::parse("http://[::1]:5173/?q=1").unwrap();
        assert_eq!(link.through(5174), "http://[::1]:5174/?q=1");
        let link = LoopbackLink::parse("HTTP://user@LocalHost:4000#x").unwrap();
        assert_eq!(link.through(4001), "HTTP://user@LocalHost:4001#x");
    }

    #[test]
    fn a_link_naming_no_port_is_at_its_schemes() {
        assert_eq!(LoopbackLink::parse("http://localhost/docs").unwrap().port(), 80);
        let link = LoopbackLink::parse("https://localhost").unwrap();
        assert_eq!((link.port(), link.through(8443)), (443, "https://localhost:8443".to_string()));
    }

    #[test]
    fn any_other_link_is_not_the_loopbacks() {
        for other in [
            "http://example.com:3000/",
            "http://localhost.example.com:3000/",
            "http://127.0.0.2:3000/",
            "http://[::2]:3000/",
            "ftp://localhost:21/",
            "file:///tmp/a",
            "localhost:3000",
            "http://localhost:0/",
            "http://localhost:65536/",
            "http://localhost:30x/",
            "http://example.com/?to=localhost:3000",
        ] {
            assert_eq!(LoopbackLink::parse(other), None, "{other}");
        }
    }
}
