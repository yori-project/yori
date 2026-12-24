//! Tests of a report's exact JSON and its bounds.

use super::*;
use crate::usage::saved::UsageFile;
use serde_json::{Value, json};
use yori_client::UsageId;

/// The app as its release 0.1.31.
const RELEASED: &str = "0.1.31+a1b2c3d";

fn machine(key: &str, told: Option<u8>, reached: Option<ReachedMachine>) -> OwnedMachine {
    OwnedMachine { key: key.into(), told: told.map(|n| UsageId([n; UsageId::BYTES])), reached }
}

/// A machine reached with `sessions`, whose daemon said nothing more.
fn with(sessions: usize) -> Option<ReachedMachine> {
    Some(ReachedMachine { sessions, ..ReachedMachine::default() })
}

/// One with no session, whose daemon said it is `release`.
fn of_release(release: &str) -> Option<ReachedMachine> {
    Some(ReachedMachine { release: Some(release.into()), ..ReachedMachine::default() })
}

/// What is saved once `machines` have told their IDs.
fn saved(name: &str, machines: &[OwnedMachine]) -> Saved {
    let path = std::env::temp_dir().join(format!("yori-usage-report-{name}-{}.json", std::process::id()));
    let file = UsageFile::at(path);
    let mut saved = file.read_or_make().unwrap();
    file.delete();
    saved.learn(machines, true);
    saved
}

fn sent(saved: &Saved, app: &str, machines: &[OwnedMachine]) -> Value {
    serde_json::to_value(Report::of(saved, Version::parse(app), machines)).unwrap()
}

#[test]
fn a_report_holds_the_install_and_what_is_known_of_each_machine_and_nothing_else() {
    let whole = ReachedMachine { sessions: 3, system: Some(System::Windows), release: Some("0.1.32".into()) };
    let machines =
        [machine("local", Some(0xab), Some(whole)), machine("off", None, None), machine("old", None, with(12))];
    let mut saved = saved("fields", &machines);
    let expected = json!({
        "install": saved.install(),
        "system": std::env::consts::OS,
        "version": "0.1.31",
        "machines": [
            { "id": "ab".repeat(16), "sessions": 3, "system": "windows", "version": "0.1.32" },
            {},
            { "sessions": 12 },
        ],
    });
    assert_eq!(sent(&saved, RELEASED, &machines), expected);
    // One not reached now is known by what it told before.
    saved.learn(&[machine("off", Some(0xcd), with(1))], false);
    assert_eq!(sent(&saved, RELEASED, &machines)["machines"][1], json!({ "id": "cd".repeat(16) }));
}

#[test]
fn an_app_that_isnt_a_release_says_no_version() {
    let saved = saved("app", &[]);
    for app in ["0.1.31+a1b2c3d.local", "0.1.31+unknown.local", "0.1.31", "0.1.100000+a1b2c3d"] {
        let expected = json!({ "install": saved.install(), "system": std::env::consts::OS, "machines": [] });
        assert_eq!(sent(&saved, app, &[]), expected, "{app}");
    }
}

#[test]
fn a_version_the_collector_would_refuse_is_left_out_alone() {
    for taken in ["0.0.0", "0.1.31", "99999.99999.99999"] {
        let machines = [machine("a", None, of_release(taken))];
        assert_eq!(sent(&saved("taken", &[]), RELEASED, &machines)["machines"][0]["version"], taken);
    }
    let refused = [
        "",
        "0.1",
        "0.1.31.2",
        "0.1.",
        ".1.31",
        "0..31",
        "0.1.100000",
        "v0.1.31",
        "0.1.31-dirty",
        "0.1.+31",
        " 0.1.31",
        "0.1.31\n",
        "0,1,31",
        "0.1.3\u{0661}",
    ];
    for refused in refused {
        let machines = [machine("odd", None, of_release(refused)), machine("next", None, of_release("0.1.31"))];
        let sent = sent(&saved("refused", &[]), RELEASED, &machines);
        let expected = json!([{ "sessions": 0 }, { "sessions": 0, "version": "0.1.31" }]);
        assert_eq!(sent["machines"], expected, "{refused:?}");
    }
}

#[test]
fn a_report_stays_within_what_the_collector_takes() {
    let longest =
        ReachedMachine { sessions: 200_000, system: Some(System::Windows), release: Some("99999.99999.99999".into()) };
    let machines: Vec<_> = (0..300).map(|n| machine(&format!("m{n}"), Some(1), Some(longest.clone()))).collect();
    let app = Version::parse("99999.99999.99999+a1b2c3d");
    let sent = serde_json::to_vec(&Report::of(&saved("bounds", &machines), app, &machines)).unwrap();
    assert!(sent.len() <= 32 * 1024, "{} bytes", sent.len());
    let sent: Value = serde_json::from_slice(&sent).unwrap();
    assert_eq!(sent["machines"].as_array().unwrap().len(), 256);
    assert_eq!(sent["machines"][0]["sessions"], 100_000);
    assert_eq!(sent["machines"][255]["version"], "99999.99999.99999");
}
