//! Stage only the crates named by a reviewed crates.io lock, in a disposable Cargo home.
use crate::{
    read,
    versions::{Change, name},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
use toml_edit::{DocumentMut, value};

const REGISTRY: &str = "index.crates.io-1949cf8c6b5b557f";

pub(super) fn export(source: &Path, out: &Path) -> Result<()> {
    let manifest = read(Path::new("Cargo.toml"))?;
    let version = crate::workspace_version(&manifest)?;
    let lock = read(Path::new("Cargo.lock"))?;
    let change = Change::locked(version)?;
    fs::create_dir(out)?;
    export_locked(source, out, &lock, &change, version)
}

fn export_locked(source: &Path, out: &Path, lock: &DocumentMut, change: &Change<'_>, version: &str) -> Result<()> {
    for name in change.registry_names(lock)? {
        let expected = change.checksum(lock, name)?;
        let package = Package::load(source, name, version)?;
        ensure!(package.checksum == expected, "lock mismatch for {name}");
        package.install(out, name, version)?;
    }
    Ok(())
}

pub(super) fn prepare(
    source: &Path,
    home: &Path,
    lock: &mut DocumentMut,
    change: &Change<'_>,
    next: &str,
) -> Result<()> {
    let names = change.registry_names(lock)?;
    let mut resolved = lock.clone();
    for entry in resolved["package"].as_array_of_tables_mut().context("invalid lockfile")?.iter_mut() {
        let name = name(entry)?;
        if !names.contains(&name) {
            continue;
        }
        let package = Package::load(source, name, next)?;
        package.install(home, name, next)?;
        entry["version"] = value(next);
        entry["checksum"] = value(package.checksum);
    }
    change.apply(lock, &resolved)
}

#[derive(Deserialize)]
struct Record {
    name: String,
    vers: String,
    cksum: String,
}

struct Package {
    archive: Vec<u8>,
    index: Vec<u8>,
    checksum: String,
}

impl Package {
    fn load(source: &Path, name: &str, version: &str) -> Result<Self> {
        ensure!(
            name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "invalid crate name {name}"
        );
        let index = regular(&source.join("index/yo/ri").join(name))?;
        let archive = regular(&source.join(format!("{name}-{version}.crate")))?;
        Self::validate(name, version, index, archive)
    }

    fn validate(name: &str, version: &str, index: Vec<u8>, archive: Vec<u8>) -> Result<Self> {
        let record: Record = serde_json::from_slice(&index)?;
        ensure!(record.name == name && record.vers == version, "unexpected index record for {name} {version}");
        let checksum = format!("{:x}", Sha256::digest(&archive));
        ensure!(record.cksum == checksum, "archive mismatch for {name}");
        Ok(Self { archive, index, checksum })
    }

    fn install(&self, home: &Path, name: &str, version: &str) -> Result<()> {
        let cache = home.join("registry/cache").join(REGISTRY);
        let entries = home.join("registry/index").join(REGISTRY).join(".cache/yo/ri");
        fs::create_dir_all(&cache)?;
        fs::create_dir_all(&entries)?;
        fs::write(cache.join(format!("{name}-{version}.crate")), &self.archive)?;
        // Pinned Cargo sparse cache v3, index schema 2. Cargo validates the result offline.
        let mut bytes = b"\x03\x02\0\0\0etag: \"yori-staged\"\0".to_vec();
        bytes.extend_from_slice(version.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&self.index);
        bytes.push(0);
        fs::write(entries.join(name), bytes)?;
        Ok(())
    }
}

fn regular(path: &Path) -> Result<Vec<u8>> {
    ensure!(
        path.symlink_metadata().with_context(|| path.display().to_string())?.is_file(),
        "expected a file at {}",
        path.display()
    );
    Ok(fs::read(path)?)
}

#[cfg(test)]
mod tests;
