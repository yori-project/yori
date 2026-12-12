//! A link to a machine's own loopback (`http://localhost:3000/docs`),
//! which on another machine's pane leads to that machine's server, not
//! this device's: opened through a forward of its port, everything but
//! the port kept.
//!
//! The link is read by the URL standard's parser, the one browsers follow,
//! so the host taken as the loopback here is the host the browser goes to:
//! a link a browser sends elsewhere (`http://example.com\@localhost:3000`)
//! is never forwarded, and the link opened is the browser's own reading of
//! it.

use std::net::{Ipv4Addr, Ipv6Addr};
use url::{Host, Url};

/// The host that names a machine's own loopback by name; `localhost.` is
/// the same name, fully qualified.
const LOOPBACK_NAMES: [&str; 2] = ["localhost", "localhost."];

/// A link whose host is its machine's loopback, over HTTP or HTTPS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopbackLink {
    /// The link as the browser reads it.
    url: Url,
    /// The port it names, or its scheme's (80, 443) when it names none.
    port: u16,
}

impl LoopbackLink {
    /// `target` as a link to its machine's loopback over HTTP or HTTPS:
    /// `localhost`, `127.0.0.1` or `[::1]`, the addresses the forward
    /// reaches there. `None` for any other link.
    pub fn parse(target: &str) -> Option<LoopbackLink> {
        let url = Url::parse(target).ok()?;
        if !matches!(url.scheme(), "http" | "https") || !url.host().is_some_and(is_loopback) {
            return None;
        }
        let port = url.port_or_known_default().filter(|p| *p != 0)?;
        Some(LoopbackLink { url, port })
    }

    /// The port on the machine it leads to.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The link at `local` on this device's loopback: the forward of its
    /// port.
    pub fn through(&self, local: u16) -> String {
        let mut url = self.url.clone();
        url.set_port(Some(local)).expect("an HTTP link with a host takes a port");
        url.into()
    }
}

/// Whether `host`, as the browser reads it, is a machine's own loopback.
fn is_loopback(host: Host<&str>) -> bool {
    match host {
        Host::Domain(name) => LOOPBACK_NAMES.contains(&name),
        Host::Ipv4(address) => address == Ipv4Addr::LOCALHOST,
        Host::Ipv6(address) => address == Ipv6Addr::LOCALHOST,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `link` through a forward at `local`, or `None` when it isn't a
    /// link to its machine's loopback; with the port it leads to.
    fn through(link: &str, local: u16) -> Option<(u16, String)> {
        LoopbackLink::parse(link).map(|l| (l.port(), l.through(local)))
    }

    #[test]
    fn a_link_to_the_loopback_opens_at_the_forward_with_everything_else_kept() {
        for (link, port, opened) in [
            ("http://localhost:3000/guide/start?lang=en#top", 3000, "http://localhost:3001/guide/start?lang=en#top"),
            ("https://127.0.0.1:8443", 8443, "https://127.0.0.1:3001/"),
            ("http://[::1]:5173/?q=1", 5173, "http://[::1]:3001/?q=1"),
            // The browser's own spellings of the same host and scheme.
            ("HTTP://user@LocalHost:4000#x", 4000, "http://user@localhost:3001/#x"),
            ("http://LOCALHOST:3000/", 3000, "http://localhost:3001/"),
            ("http://%6cocalhost:3000/a", 3000, "http://localhost:3001/a"),
            ("http://127.1:3000/", 3000, "http://127.0.0.1:3001/"),
            ("http://localhost.:3000/", 3000, "http://localhost.:3001/"),
            ("http://user:secret@localhost:3000/", 3000, "http://user:secret@localhost:3001/"),
        ] {
            assert_eq!(through(link, 3001), Some((port, opened.to_string())), "{link}");
        }
    }

    #[test]
    fn a_link_naming_no_port_is_at_its_schemes() {
        assert_eq!(through("http://localhost/docs", 3001), Some((80, "http://localhost:3001/docs".into())));
        assert_eq!(through("https://localhost", 3001), Some((443, "https://localhost:3001/".into())));
    }

    #[test]
    fn a_link_the_browser_takes_elsewhere_is_not_the_loopbacks() {
        for other in [
            // A browser ends the host at a backslash, as at a slash: these
            // go to example.com, whatever follows.
            "http://example.com\\@localhost:3000/",
            "http://example.com\\localhost:3000/",
            // What comes before an `@` is a user, not the host.
            "http://localhost:3000@example.com/",
            "http://example.com:3000/",
            "http://localhost.example.com:3000/",
            "http://example.com/?to=localhost:3000",
        ] {
            assert_eq!(through(other, 3001), None, "{other}");
        }
    }

    #[test]
    fn any_other_link_is_not_the_loopbacks() {
        for other in [
            // Other loopback addresses, and the any-address, which the
            // forward doesn't reach: the forward is to 127.0.0.1 and ::1.
            "http://127.0.0.2:3000/",
            "http://0.0.0.0:3000/",
            "http://[::ffff:127.0.0.1]:3000/",
            "http://[::2]:3000/",
            "ftp://localhost:21/",
            "file:///tmp/a",
            "localhost:3000",
            "http://localhost:0/",
            "http://localhost:65536/",
            "http://localhost:30x/",
        ] {
            assert_eq!(through(other, 3001), None, "{other}");
        }
    }
}
