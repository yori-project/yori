//! The only executable a portable panel ever reaches: the app's own,
//! compiled in by `build.rs`.
use super::{github, storage::Result};

const EMBEDDED: Option<(&[u8], &str)> = include!(concat!(env!("OUT_DIR"), "/panel-runner.rs"));

pub(super) fn verified() -> Result<&'static [u8]> {
    let (bytes, pin) = EMBEDDED.ok_or("This build has no portable panel runner")?;
    github::verify(bytes, pin).map_err(|_| "The portable panel runner does not match its pin")?;
    Ok(bytes)
}

#[test]
fn an_embedded_runner_matches_its_pin() {
    assert_eq!(verified().is_ok(), EMBEDDED.is_some());
}
