//! The app pins its test authority, releases and runner independently.
//! Module bytes never reach a native launch path.
use super::{
    Endpoint, WITHIN, github, signed,
    storage::{Directory, Result},
};
use crate::panel::{package::Package, protocol::MAX_LINE};
use std::{fs::OpenOptions, io::Read, os::unix::fs::OpenOptionsExt, path::PathBuf, time::Instant};

#[cfg(test)]
mod tests;

const ROOT: Option<&str> = option_env!("YORI_PORTABLE_ROOT_SHA256");
const RELEASES: Option<&str> = option_env!("YORI_PORTABLE_RELEASES_SHA256");
const RUNNER: Option<&str> = option_env!("YORI_PORTABLE_RUNNER_SHA256");
const MISSING: &str = "Portable test input unavailable";
const RUNNER_LIMIT: usize = 32 * 1024 * 1024;
const MODULE_LIMIT: usize = MAX_LINE - size_of::<u32>();
const MODULE: &str = "module.wasm";
#[cfg(target_os = "macos")]
const HELPER: &str = "panel-runner";

pub(super) fn enabled() -> bool {
    crate::panel::fixture() && ROOT.is_some()
}

pub(super) fn root() -> Result<Vec<u8>> {
    pinned("root.json", ROOT, signed::LIMIT)
}

pub(super) fn releases() -> Result<Vec<signed::Envelope>> {
    let bytes = pinned("packages.json", RELEASES, MAX_LINE)?;
    serde_json::from_slice(&bytes).map_err(|_| MISSING)
}

pub(super) fn listed() -> Result<Vec<u8>> {
    read("listed.json", signed::LIMIT)
}

fn pinned(name: &str, digest: Option<&str>, limit: usize) -> Result<Vec<u8>> {
    let pin = digest.filter(|_| enabled()).ok_or(MISSING)?;
    let bytes = read(name, limit)?;
    github::verify(&bytes, pin)?;
    Ok(bytes)
}

fn read(name: &str, limit: usize) -> Result<Vec<u8>> {
    let dir = PathBuf::from(std::env::var_os("YORI_TEST_PANEL").ok_or(MISSING)?);
    read_regular(&dir.join(name), limit)
}

fn read_regular(path: &std::path::Path, limit: usize) -> Result<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| MISSING)?;
    if !file.metadata().map_err(|_| MISSING)?.is_file() {
        return Err(MISSING);
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(|_| MISSING)?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err(MISSING);
    }
    Ok(bytes)
}

pub(super) fn module(dir: &Directory, package: &Package) -> Result<Vec<u8>> {
    if !enabled() || !package.portable() {
        return Err(MISSING);
    }
    let cached = dir.read(MODULE)?;
    let bytes = match cached {
        Some(ref bytes) => bytes,
        None => &read(&package.asset, MODULE_LIMIT)?,
    };
    github::verify(bytes, &package.digest)?;
    let frame = frame(bytes)?;
    if cached.is_none() {
        dir.replace(MODULE, bytes, 0o600, |_| Ok(()))?;
    }
    Ok(frame)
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
pub(super) fn launch(package: &Package) -> Result<Endpoint> {
    let dir = super::cache::directory(package)?;
    let frame = module(&dir, package)?;
    let runner = pinned("panel-runner", RUNNER, RUNNER_LIMIT)?;
    let host = Endpoint::launch(&runner, super::BWRAP).map_err(|_| "Cannot isolate portable runner")?;
    connect(host, &frame)
}

#[cfg(target_os = "macos")]
pub(super) fn prepare(dir: &Directory) -> Result<PathBuf> {
    let runner = pinned(HELPER, RUNNER, RUNNER_LIMIT)?;
    dir.replace(HELPER, &runner, 0o500, |_| Ok(()))?;
    Ok(dir.path(HELPER))
}

pub(super) fn remove(dir: &Directory) -> Result<()> {
    #[cfg(target_os = "macos")]
    dir.remove(HELPER)?;
    dir.remove(MODULE)
}
