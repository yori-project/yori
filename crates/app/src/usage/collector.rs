//! Yori's collector: where reports go, and sending it one. Only a build
//! made for a release knows its address.

use super::sent_report::Report;
use crate::https;
use ureq::http::StatusCode;

/// Where this build's reports go, and how they are sent there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Collector {
    address: &'static str,
    scheme: https::Scheme,
}

impl Collector {
    /// The one this build was made with. None in any build but a release's.
    #[cfg(not(feature = "harness"))]
    pub fn of_this_build() -> Option<Collector> {
        option_env!("YORI_USAGE_COLLECTOR")
            .filter(|address| address.starts_with("https://"))
            .map(|address| Collector { address, scheme: https::Scheme::HttpsOnly })
    }

    /// A harness build's: only a stand-in on this machine, as the harness
    /// names it, so no test ever reports to the real one.
    #[cfg(feature = "harness")]
    pub fn of_this_build() -> Option<Collector> {
        Collector::stand_in(std::env::var("YORI_USAGE_COLLECTOR").ok()?)
    }

    /// The stand-in at `address`, unless that is another machine's.
    #[cfg(any(feature = "harness", test))]
    pub fn stand_in(address: String) -> Option<Collector> {
        let url = url::Url::parse(&address).ok()?;
        let here = match url.host()? {
            url::Host::Ipv4(ip) => ip.is_loopback(),
            url::Host::Ipv6(ip) => ip.is_loopback(),
            url::Host::Domain(_) => false,
        };
        // Read once in a run, so it is kept for the rest of it.
        (here && url.scheme() == "http").then(|| Collector { address: address.leak(), scheme: https::Scheme::PlainToo })
    }

    /// Send `report`, unless `allowed` says no by the time all is ready to
    /// connect: whether the collector took it. Only the answer's status is
    /// read.
    pub fn send(self, report: &Report, allowed: impl Fn() -> bool + Send + Sync + 'static) -> bool {
        let Ok(body) = serde_json::to_vec(report) else { return false };
        https::client_while(self.scheme, allowed)
            .post(self.address)
            .header("User-Agent", "yori")
            .content_type("application/json")
            .send(&body)
            .is_ok_and(|answer| answer.status() == StatusCode::NO_CONTENT)
    }
}

#[cfg(test)]
mod tests;
