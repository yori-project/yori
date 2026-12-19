//! Carry only joint release versions and checksums across a Cargo resolution.
use anyhow::{Context, Result, ensure};
use semver::Version;
use toml_edit::{ArrayOfTables, DocumentMut, Table, value};

const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

pub(super) struct Change<'a> {
    current: &'a str,
    next: &'a str,
}

impl<'a> Change<'a> {
    pub(super) fn new(current: &'a str, next: &'a str) -> Result<Self> {
        let version = Version::parse(next)?;
        ensure!(version.pre.is_empty() && version.build.is_empty(), "expected a stable X.Y.Z release");
        ensure!(version > Version::parse(current)?, "{next} must be newer than {current}");
        Ok(Self { current, next })
    }

    pub(super) fn registry_names<'b>(&self, lock: &'b DocumentMut) -> Result<Vec<&'b str>> {
        let mut names = Vec::new();
        for package in packages(lock)? {
            if self.joint(package)? && package.contains_key("source") {
                ensure!(package["source"].as_str() == Some(REGISTRY), "expected a crates.io dependency");
                names.push(name(package)?);
            }
        }
        ensure!(!names.is_empty(), "no joint registry packages found");
        Ok(names)
    }

    pub(super) fn apply(&self, lock: &mut DocumentMut, resolved: &DocumentMut) -> Result<()> {
        for package in lock["package"].as_array_of_tables_mut().context("invalid lockfile")?.iter_mut() {
            if !self.joint(package)? {
                continue;
            }
            if package.contains_key("source") {
                let checksum = self.checksum(resolved, name(package)?)?;
                package["checksum"] = value(checksum);
            }
            package["version"] = value(self.next);
        }
        Ok(())
    }

    pub(super) fn locked(version: &'a str) -> Result<Self> {
        Version::parse(version)?;
        Ok(Self { current: version, next: version })
    }

    fn joint(&self, package: &Table) -> Result<bool> {
        let name = name(package)?;
        if !name.starts_with("yori-") || name == "yori-relay-protocol" {
            return Ok(false);
        }
        ensure!(package["version"].as_str() == Some(self.current), "{name} is out of step with {}", self.current);
        Ok(true)
    }

    pub(super) fn checksum<'b>(&self, resolved: &'b DocumentMut, wanted: &str) -> Result<&'b str> {
        let mut entries = packages(resolved)?.iter().filter(|entry| entry["name"].as_str() == Some(wanted));
        let package = entries.next().with_context(|| format!("missing {wanted}"))?;
        ensure!(entries.next().is_none(), "ambiguous {wanted}");
        ensure!(package.get("source").and_then(|s| s.as_str()) == Some(REGISTRY), "unexpected source for {wanted}");
        ensure!(package["version"].as_str() == Some(self.next), "Cargo did not resolve {wanted} {}", self.next);
        package.get("checksum").and_then(|s| s.as_str()).with_context(|| format!("missing checksum for {wanted}"))
    }
}

fn packages(lock: &DocumentMut) -> Result<&ArrayOfTables> {
    lock.get("package").and_then(|p| p.as_array_of_tables()).context("invalid lockfile")
}

pub(super) fn name(package: &Table) -> Result<&str> {
    package.get("name").and_then(|s| s.as_str()).context("missing package name")
}

#[cfg(test)]
mod tests;
