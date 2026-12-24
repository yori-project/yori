//! Tests of which addresses a harness build reports to, and of a report
//! withdrawn as it is sent.

use super::*;
use crate::usage::saved::UsageFile;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use yori_version::Version;

#[test]
fn a_harness_build_reports_only_to_a_stand_in_on_this_machine() {
    for address in ["http://127.0.0.1:4000/v2/report", "http://[::1]:4000/v2/report"] {
        assert!(Collector::stand_in(address.into()).is_some(), "{address}");
    }
    let elsewhere = [
        "https://collector.example/v2/report",
        "http://collector.example/v2/report",
        "http://192.0.2.1/v2/report",
        "http://localhost.example/v2/report",
        "http://127.0.0.1@collector.example/v2/report",
        "",
    ];
    for address in elsewhere {
        assert_eq!(Collector::stand_in(address.into()), None, "{address}");
    }
}

#[test]
fn a_report_no_longer_allowed_when_all_is_ready_connects_to_nobody() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let collector = Collector::stand_in(format!("http://{}/v2/report", listener.local_addr().unwrap())).unwrap();
    let file = UsageFile::at(std::env::temp_dir().join(format!("yori-usage-refused-{}.json", std::process::id())));
    let report = Report::of(&file.read_or_make().unwrap(), Version::parse("0.1.31"), &[]);
    file.delete();
    for allowed_times in [0, 1] {
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        let allowed = move || count.fetch_add(1, Ordering::SeqCst) < allowed_times;
        assert!(!collector.send(&report, allowed));
        assert_eq!(asked.load(Ordering::SeqCst), allowed_times + 1, "asked until refused");
        assert!(listener.accept().is_err(), "connected though refused after {allowed_times}");
    }
}
