//! Portable releases signed by throwaway publishers.
use super::super::signed::{Envelope, RELEASE};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use std::{path::Path, process::Command};

pub(in super::super) fn release(version: &str) -> Value {
    json!({"id":"garden","name":"Garden","repository":"https://github.com/example/garden",
        "version":version,"target":"wasm32-wasip1","api":4,"asset":"panel-v4.wasm",
        "source":"b".repeat(40),"scopes":["storage"],"digest":"a".repeat(64)})
}

/// A native release of the same panel.
pub(in super::super) fn native(version: &str, target: &str) -> Value {
    let mut value = release(version);
    value.as_object_mut().unwrap().remove("source");
    value["team"] = json!("SAMPLE1234");
    value["target"] = json!(target);
    value["asset"] = json!(format!("garden-{target}"));
    value
}

/// Run one ignored test in a process with its own app home, in fixture mode
/// when it has a fixture folder. Both come from the environment, which tests
/// must not share.
pub(in super::super) fn run_alone(test: &str, fixtures: Option<&Path>, home: &Path) -> (bool, String) {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", test, "--ignored"]).env("YORI_APP_HOME", home);
    match fixtures {
        Some(folder) => command.env("YORI_TEST_PANEL", folder),
        None => command.env_remove("YORI_TEST_PANEL"),
    };
    let run = command.output().unwrap();
    let said = String::from_utf8_lossy(&[run.stdout, run.stderr].concat()).into_owned();
    assert!(said.contains("running 1 test"), "{said}");
    (run.status.success(), said)
}

pub(in super::super) fn seal(manifest: &Value, publisher: u8) -> Vec<u8> {
    let key = Ed25519KeyPair::from_seed_unchecked(&[publisher; 32]).unwrap();
    let payload = manifest.to_string();
    let signature = key.sign(format!("{RELEASE}{payload}").as_bytes()).as_ref().to_vec();
    serde_json::to_vec(&Envelope { key: key.public_key().as_ref().try_into().unwrap(), signature, payload }).unwrap()
}
