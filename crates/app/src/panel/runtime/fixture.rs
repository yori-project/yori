//! A test build pins its catalogue's authority and releases apart from the
//! folder that supplies them.
use super::{github, signed, storage::Result};
use crate::language::messages::extensions as says;
use crate::panel::{package::Package, protocol::MAX_LINE};
use std::{
    fs::OpenOptions,
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const ROOT: Option<&str> = option_env!("YORI_PORTABLE_ROOT_SHA256");
const RELEASES: Option<&str> = option_env!("YORI_PORTABLE_RELEASES_SHA256");

pub(super) fn enabled() -> bool {
    crate::panel::fixture() && ROOT.is_some()
}

pub(super) fn root() -> Result<Vec<u8>> {
    pinned("root.json", ROOT, signed::LIMIT)
}

pub(super) fn releases() -> Result<Vec<signed::Envelope>> {
    let bytes = pinned("packages.json", RELEASES, MAX_LINE)?;
    serde_json::from_slice(&bytes).map_err(|_| says::invalid_release())
}

pub(super) fn listed() -> Result<Vec<u8>> {
    read("listed/approvals.json", signed::LIMIT)
}

/// A release's asset. A portable catalogue names each by its digest, since
/// every version has the same file name.
pub(super) fn asset(package: &Package, limit: u64) -> Result<Vec<u8>> {
    read(if enabled() { &package.digest } else { &package.asset }, limit as usize)
}

fn pinned(name: &str, digest: Option<&str>, limit: usize) -> Result<Vec<u8>> {
    let pin = digest.filter(|_| enabled()).ok_or_else(says::invalid_release)?;
    let bytes = read(name, limit)?;
    github::verify(&bytes, pin)?;
    Ok(bytes)
}

pub(super) fn read(name: &str, limit: usize) -> Result<Vec<u8>> {
    let dir = PathBuf::from(std::env::var_os("YORI_TEST_PANEL").ok_or_else(says::invalid_release)?);
    read_regular(&dir.join(name), limit)
}

fn read_regular(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| says::invalid_release())?;
    if !file.metadata().map_err(|_| says::invalid_release())?.is_file() {
        return Err(says::invalid_release());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(|_| says::invalid_release())?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err(says::invalid_release());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
