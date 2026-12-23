//! A portable panel is data handed to the app's own runner. Module bytes
//! never reach a native launch path.
use super::{
    Endpoint, WITHIN, github,
    storage::{Directory, Result},
};
use crate::panel::{package::Package, protocol::MAX_LINE};
use std::time::Instant;

#[cfg(test)]
pub(super) mod samples;
#[cfg(all(test, target_os = "linux"))]
mod sandbox_tests;
#[cfg(test)]
mod tests;

const MODULE_LIMIT: usize = MAX_LINE - size_of::<u32>();
const MODULE: &str = "module.wasm";
const MISSING: &str = "Cannot verify the installed panel";
#[cfg(target_os = "macos")]
const HELPER: &str = "panel-runner";

/// Fetch the module only when none is stored. One that fails its check is
/// refused, never replaced.
pub(super) fn install(dir: &Directory, package: &Package) -> Result<()> {
    if let Some(bytes) = dir.read(MODULE)? {
        return github::verify(&bytes, &package.digest);
    }
    let bytes = github::download(package)?;
    frame(&bytes)?;
    dir.replace(MODULE, &bytes, 0o600, |_| Ok(()))
}

/// The installed module, checked again and framed for the runner.
pub(super) fn module(dir: &Directory, package: &Package) -> Result<Vec<u8>> {
    let bytes = dir.read(MODULE)?.ok_or(MISSING)?;
    github::verify(&bytes, &package.digest)?;
    frame(&bytes)
}

fn frame(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.len() > MODULE_LIMIT || !bytes.starts_with(b"\0asm\x01\0\0\0") {
        return Err("Invalid portable panel");
    }
    Ok([&(bytes.len() as u32).to_le_bytes()[..], bytes].concat())
}

pub(super) fn connect(mut endpoint: Endpoint, frame: &[u8]) -> Result<Endpoint> {
    const FAILED: &str = "Portable runner refused the panel";
    let answer = endpoint.exchange(frame, Instant::now() + WITHIN).map_err(|_| FAILED)?;
    if answer != b"ready" {
        return Err(FAILED);
    }
    Ok(endpoint)
}

#[cfg(target_os = "linux")]
pub(super) fn launch(frame: &[u8]) -> Result<Endpoint> {
    let runner = super::runner::verified()?;
    let host = Endpoint::launch(runner, super::BWRAP)
        .map_err(|_| "Cannot start the extension. Bubblewrap is missing or isolation is blocked.")?;
    connect(host, frame)
}

#[cfg(target_os = "macos")]
pub(super) fn prepare(
    dir: &Directory,
    check: impl FnOnce(&std::path::Path) -> Result<()>,
) -> Result<std::path::PathBuf> {
    dir.replace(HELPER, super::runner::verified()?, 0o500, check)?;
    Ok(dir.path(HELPER))
}

pub(super) fn remove(dir: &Directory) -> Result<()> {
    #[cfg(target_os = "macos")]
    dir.remove(HELPER)?;
    dir.remove(MODULE)
}
