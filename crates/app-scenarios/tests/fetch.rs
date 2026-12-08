//! `yori-app-scenario fetch`: it takes the programs this end takes from a
//! release, `yori` and the relay program, `yori-relay`, and refuses any
//! other without fetching anything.

use std::process::Command;

#[test]
fn fetch_takes_yori_and_the_relay_program_and_nothing_else() {
    let out = Command::new(env!("CARGO_BIN_EXE_yori-app-scenario")).args(["fetch", "yori-app"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("[possible values: yori, yori-relay]"), "{said}");
}
