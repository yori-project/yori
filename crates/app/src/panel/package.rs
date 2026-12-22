//! Release metadata has no authority until checked by the host.
pub use super::manifest::*;
pub const TARGET: &str = if cfg!(target_os = "macos") { "aarch64-apple-darwin" } else { "x86_64-unknown-linux-musl" };
pub const INVALID: &str = "Invalid panel release";
#[cfg(feature = "harness")]
pub const PORTABLE_TARGET: &str = "wasm32-wasip1";

#[cfg(feature = "harness")]
impl Manifest {
    fn valid_portable(&self, url: &str) -> bool {
        self.valid_metadata(url)
            && self.target == PORTABLE_TARGET
            && self.asset == "panel-v4.wasm"
            && self.team.is_empty()
            && self.revision.len() == 40
            && self.revision.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    }
}
impl Scope {
    pub fn label(self) -> &'static str {
        match self {
            Self::Storage => "private storage",
            Self::Project => "project name",
            Self::Selection => "selected text",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approval {
    Blocked,
    Approved,
    Unlisted,
    Offline(bool),
    Unavailable,
    Invalid,
    Busy,
    Damaged,
    Repaired,
    Interrupted,
    Stale,
}
impl Approval {
    pub fn permitted(self) -> bool {
        matches!(self, Self::Approved | Self::Unlisted | Self::Offline(_))
    }
    pub fn approved(self) -> bool {
        matches!(self, Self::Approved | Self::Offline(true))
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Blocked => "Blocked release",
            Self::Approved => "Approved by Yori",
            Self::Unlisted => "Unlisted · review publisher",
            Self::Offline(true) => "Approved · offline cache",
            Self::Offline(false) => "Unlisted · offline cache",
            Self::Unavailable => "Policy unavailable · check disk or connection",
            Self::Busy => "Policy busy · refresh shortly",
            Self::Damaged => "Policy damaged · restore verified backup",
            Self::Interrupted => "Reconnect to finish policy refresh",
            Self::Repaired => "Policy restored · refresh again",
            Self::Stale => "Approval list expired",
            Self::Invalid => "Policy rejected · verify signed list",
        }
    }
}
#[derive(Clone)]
pub struct Package {
    pub generation: u64,
    pub previous: Option<String>,
    metadata: Vec<u8>,
    pub(super) release: Manifest,
    pub(super) identity: String,
    pub fingerprint: String,
    pub approval: Approval,
    pub(super) source: Source,
    pub grants: Grants,
}
impl std::ops::Deref for Package {
    type Target = Manifest;
    fn deref(&self) -> &Manifest {
        &self.release
    }
}
#[derive(Clone)]
pub enum Source {
    Signed,
    #[cfg(any(feature = "harness", test))]
    Fixture,
}
impl Source {
    pub fn is_fixture(&self) -> bool {
        match self {
            Self::Signed => false,
            #[cfg(any(feature = "harness", test))]
            Self::Fixture => true,
        }
    }
}

#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
impl Package {
    pub(super) fn verified(bytes: &[u8], source: Source, expected: Option<&str>) -> Result<Self, &'static str> {
        use super::runtime::signed::{self, Envelope, RELEASE};
        let envelope = Envelope::verify(bytes, RELEASE).map_err(|_| "Publisher signature verification failed")?;
        let release: Manifest = super::object::parse(envelope.payload.as_bytes()).map_err(|_| INVALID)?;
        let url = expected.unwrap_or(&release.repository);
        if !signed::pin(&release.digest) {
            return Err(INVALID);
        }
        let identity = source.identity(&release, url, &envelope.key)?;
        Ok(Self {
            release,
            identity,
            fingerprint: envelope.fingerprint(),
            source,
            grants: Grants::new(),
            approval: Approval::Unavailable,
            generation: 0,
            previous: None,
            metadata: bytes.to_vec(),
        })
    }
    pub(super) fn envelope(&self) -> &[u8] {
        &self.metadata
    }
}
#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
impl Source {
    fn identity(&self, release: &Manifest, url: &str, key: &[u8]) -> Result<String, &'static str> {
        use super::runtime::signed::hash;
        #[cfg(feature = "harness")]
        if self.is_fixture() && release.valid_portable(url) {
            return Ok(hash(
                &[b"portable-v1\0".as_slice(), key, url.as_bytes(), b"\0", release.id.as_bytes()].concat(),
            ));
        }
        if release.target != TARGET || !release.valid(url) {
            return Err(INVALID);
        }
        Ok(hash(&[key, release.team.as_bytes(), url.as_bytes()].concat()))
    }
}

impl Package {
    #[cfg(feature = "harness")]
    pub fn portable(&self) -> bool {
        self.source.is_fixture() && self.target == PORTABLE_TARGET
    }

    pub fn replaces(&self, old: &Self) -> bool {
        let numbers = |m: &Manifest| {
            m.version[1..].split('.').map(|v| v.parse::<u32>().expect("validated version")).collect::<Vec<_>>()
        };
        self.identity == old.identity && self.id == old.id && numbers(self) > numbers(old)
    }
    pub fn account(&self) -> &str {
        &self.identity
    }
}
#[cfg(any(feature = "harness", test))]
pub fn examples() -> Vec<Manifest> {
    let values: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../tests/fixtures/packages.json")).expect("fixture releases");
    values
        .iter()
        .map(|value| serde_json::from_str::<Manifest>(value["payload"].as_str().unwrap()).unwrap())
        .filter(|m| m.target == TARGET)
        .collect()
}

#[cfg(test)]
pub fn fixtures() -> Vec<std::sync::Arc<Package>> {
    examples()
        .into_iter()
        .map(|m| {
            std::sync::Arc::new(Package {
                metadata: Vec::new(),
                generation: 0,
                previous: None,
                identity: m.repository.clone(),
                fingerprint: m.digest.clone(),
                release: m,
                source: Source::Fixture,
                approval: Approval::Unavailable,
                grants: Grants::new(),
            })
        })
        .collect()
}

/// Normalize only user input. Signed manifests must already be canonical.
pub fn canonical_repository(input: &str) -> Option<String> {
    let url = input.strip_suffix('/').unwrap_or(input);
    if url.len() > REPOSITORY_LIMIT || !url.is_ascii() {
        return None;
    }
    let url = url.to_ascii_lowercase();
    repository(&url).then_some(url)
}
