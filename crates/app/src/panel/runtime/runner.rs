//! The only executable a portable panel ever reaches: the app's own,
//! compiled in by `build.rs`.
use super::{github, storage::Result};
use crate::language::messages::extensions as says;

const EMBEDDED: Option<(&[u8], &str)> = include!(concat!(env!("OUT_DIR"), "/panel-runner.rs"));

pub(super) fn verified() -> Result<&'static [u8]> {
    let (bytes, pin) = EMBEDDED.ok_or_else(says::build_cannot)?;
    github::verify(bytes, pin).map_err(|_| says::build_cannot())?;
    Ok(bytes)
}

#[test]
fn an_embedded_runner_matches_its_pin() {
    assert_eq!(verified().is_ok(), EMBEDDED.is_some());
}
