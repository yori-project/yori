//! Tests of a report's exact JSON and its bounds.

use super::*;
use crate::usage::saved::UsageFile;
use yori_client::UsageId;

fn machine(key: &str, told: Option<u8>, sessions: Option<usize>) -> OwnedMachine {
    OwnedMachine { key: key.into(), told: told.map(|n| UsageId([n; UsageId::BYTES])), sessions }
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

#[test]
fn a_report_holds_the_install_and_what_is_known_of_each_machine_and_nothing_else() {
    let machines = [machine("local", Some(0xab), Some(3)), machine("off", None, None), machine("old", None, Some(12))];
    let mut saved = saved("fields", &machines);
    let sent = serde_json::to_value(Report::of(&saved, &machines)).unwrap();
    let expected = serde_json::json!({
        "install": saved.install(),
        "machines": [{ "id": "ab".repeat(16), "sessions": 3 }, {}, { "sessions": 12 }],
    });
    assert_eq!(sent, expected);
    // One not reached now is known by what it told before.
    saved.learn(&[machine("off", Some(0xcd), Some(1))], false);
    let sent = serde_json::to_value(Report::of(&saved, &machines)).unwrap();
    assert_eq!(sent["machines"][1], serde_json::json!({ "id": "cd".repeat(16) }));
}

#[test]
fn a_report_stays_within_what_the_collector_takes() {
    let machines: Vec<_> = (0..300).map(|n| machine(&format!("m{n}"), Some(1), Some(200_000))).collect();
    let sent = serde_json::to_vec(&Report::of(&saved("bounds", &machines), &machines)).unwrap();
    assert!(sent.len() <= 32 * 1024, "{} bytes", sent.len());
    let sent: serde_json::Value = serde_json::from_slice(&sent).unwrap();
    assert_eq!(sent["machines"].as_array().unwrap().len(), 256);
    assert_eq!(sent["machines"][0]["sessions"], 100_000);
}
