//! Schema shared by the offline operator and app.
pub const API: u8 = 4;
use serde::Deserialize;
use std::collections::BTreeSet;
pub type Grants = BTreeSet<Scope>;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Encrypted snapshots for this publisher and repository.
    Storage,
    /// A single read-only project label.
    Project,
    /// An explicitly shared terminal selection.
    Selection,
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub repository: String,
    pub version: String,
    pub target: String,
    pub api: u8,
    pub asset: String,
    #[cfg_attr(feature = "harness", serde(default, deserialize_with = "present"))]
    pub team: String,
    #[cfg(feature = "harness")]
    #[serde(default, rename = "source", deserialize_with = "present")]
    pub revision: String,
    pub scopes: Vec<Scope>,
    pub digest: String,
}
#[cfg(feature = "harness")]
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let value = String::deserialize(d)?;
    if value.is_empty() {
        return Err(serde::de::Error::custom("empty release identity"));
    }
    Ok(value)
}
pub const REPOSITORY_LIMIT: usize = 256;
pub fn repository(url: &str) -> bool {
    let Some(path) = url.strip_prefix("https://github.com/") else { return false };
    url.len() <= REPOSITORY_LIMIT && path.split_once('/').is_some_and(|(owner, repo)| segment(owner) && segment(repo))
}
pub fn version(tag: &str) -> bool {
    let Some(raw) = tag.strip_prefix('v') else { return false };
    raw.split('.').count() == 3 && raw.split('.').all(|n| n.parse::<u32>().is_ok_and(|v| v.to_string() == n))
}
fn segment(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && !value.starts_with('.')
        && value.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.'))
}
pub fn team(value: &str) -> bool {
    value.len() == 10 && value.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}
impl Manifest {
    pub fn valid(&self, url: &str) -> bool {
        #[cfg(feature = "harness")]
        if !self.revision.is_empty() {
            return false;
        }
        self.valid_metadata(url)
            && matches!(self.target.as_str(), "aarch64-apple-darwin" | "x86_64-unknown-linux-musl")
            && team(&self.team)
            && segment(&self.asset)
            && self.asset.ends_with(&format!("-{}", self.target))
    }
    pub(super) fn valid_metadata(&self, url: &str) -> bool {
        self.api == API
            && self.repository == url
            && repository(url)
            && version(&self.version)
            && self.valid_identity()
            && self.scopes.iter().copied().collect::<Grants>().len() == self.scopes.len()
    }
    fn valid_identity(&self) -> bool {
        segment(&self.id)
            && !self.name.trim().is_empty()
            && self.name.len() <= 60
            && self.name.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
    }
}
