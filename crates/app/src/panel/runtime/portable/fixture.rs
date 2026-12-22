//! A test build pins its catalogue's authority and releases apart from the
//! folder that supplies them.
use super::super::{github, signed, storage::Result};
use crate::panel::protocol::MAX_LINE;
use std::{
    fs::OpenOptions,
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const ROOT: Option<&str> = option_env!("YORI_PORTABLE_ROOT_SHA256");
const RELEASES: Option<&str> = option_env!("YORI_PORTABLE_RELEASES_SHA256");
const MISSING: &str = "Portable test input unavailable";

pub(in super::super) fn enabled() -> bool {
    crate::panel::fixture() && ROOT.is_some()
}

pub(in super::super) fn root() -> Result<Vec<u8>> {
    pinned("root.json", ROOT, signed::LIMIT)
}

pub(in super::super) fn releases() -> Result<Vec<signed::Envelope>> {
    let bytes = pinned("packages.json", RELEASES, MAX_LINE)?;
    serde_json::from_slice(&bytes).map_err(|_| MISSING)
}

pub(in super::super) fn listed() -> Result<Vec<u8>> {
    read("listed.json", signed::LIMIT)
}

fn pinned(name: &str, digest: Option<&str>, limit: usize) -> Result<Vec<u8>> {
    let pin = digest.filter(|_| enabled()).ok_or(MISSING)?;
    let bytes = read(name, limit)?;
    github::verify(&bytes, pin)?;
    Ok(bytes)
}

pub(super) fn read(name: &str, limit: usize) -> Result<Vec<u8>> {
    let dir = PathBuf::from(std::env::var_os("YORI_TEST_PANEL").ok_or(MISSING)?);
    read_regular(&dir.join(name), limit)
}

fn read_regular(path: &Path, limit: usize) -> Result<Vec<u8>> {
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

#[test]
fn fixture_reads_refuse_links_directories_and_oversize_files() {
    let dir = std::env::temp_dir().join(format!("panel-asset-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let module = dir.join("example.wasm");
    let link = dir.join("link");
    std::fs::write(&module, b"example").unwrap();
    std::os::unix::fs::symlink(&module, &link).unwrap();
    assert_eq!(read_regular(&module, 7).unwrap(), b"example");
    assert!(read_regular(&module, 6).is_err());
    assert!(read_regular(&link, 7).is_err());
    assert!(read_regular(&dir, 7).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
