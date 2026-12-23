//! Tests of which addresses a harness build reports to.

use super::*;

#[test]
fn a_harness_build_reports_only_to_a_stand_in_on_this_machine() {
    for address in ["http://127.0.0.1:4000/v1/report", "http://[::1]:4000/v1/report"] {
        assert!(Collector::stand_in(address.into()).is_some(), "{address}");
    }
    let elsewhere = [
        "https://collector.example/v1/report",
        "http://collector.example/v1/report",
        "http://192.0.2.1/v1/report",
        "http://localhost.example/v1/report",
        "http://127.0.0.1@collector.example/v1/report",
        "",
    ];
    for address in elsewhere {
        assert_eq!(Collector::stand_in(address.into()), None, "{address}");
    }
}
