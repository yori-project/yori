//! Release metadata has no authority until checked by the host.
pub use super::manifest::*;
pub const TARGET: &str = if cfg!(target_os = "macos") { "aarch64-apple-darwin" } else { "x86_64-unknown-linux-musl" };
pub const INVALID: &str = "Invalid panel release";
impl Scope {
    pub fn label(self) -> &'static str {
        match self {
            Self::Storage => "saving on this device",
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
/// The installed release as its review compares the new one with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub fingerprint: String,
    pub version: String,
    pub scopes: Vec<Scope>,
}
impl Installed {
    pub fn of(package: &Package) -> Self {
        Self {
            fingerprint: package.fingerprint.clone(),
            version: package.version.clone(),
            scopes: package.scopes.clone(),
        }
    }
}

/// What a person decides about the notes of the native release that a
/// portable one replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notes {
    /// Open with the native notes. They stay where they are.
    Bring,
    /// Open with the portable panel's own notes, if it has any.
    Leave,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Handover {
    /// This release would replace an installed native one, so it cannot open
    /// until `choice` is made.
    pub moving: bool,
    pub native_notes: bool,
    /// Bringing the native notes copies them out of an encrypted vault into
    /// an ordinary file.
    pub decrypts: bool,
    pub own_notes: bool,
    pub choice: Option<Notes>,
}

#[derive(Clone)]
pub struct Package {
    pub generation: u64,
    /// What is installed now, perhaps this very release.
    pub previous: Option<Installed>,
    pub handover: Option<Handover>,
    /// Its saved data is in an encrypted vault and stays there.
    pub encrypted: bool,
    publisher: [u8; 32],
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
    /// What may run on this device, in the order a new install prefers.
    /// Linux has no publisher signature check for a native executable.
    pub fn targets(&self) -> &'static [&'static str] {
        if cfg!(target_os = "macos") || self.is_fixture() { &[TARGET, PORTABLE_TARGET] } else { &[PORTABLE_TARGET] }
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
            handover: None,
            encrypted: false,
            publisher: envelope.key,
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
        if !release.valid(url) {
            return Err(INVALID);
        }
        if release.portable() {
            return Ok(hash(
                &[b"portable-v1\0".as_slice(), key, url.as_bytes(), b"\0", release.id.as_bytes()].concat(),
            ));
        }
        Ok(hash(&[key, release.team.as_bytes(), url.as_bytes()].concat()))
    }
}

impl Package {
    pub fn runs_here(&self) -> bool {
        self.source.targets().contains(&self.target.as_str())
    }

    pub fn replaces(&self, old: &Self) -> bool {
        self.identity == old.identity && self.id == old.id && self.newer(old)
    }
    /// The same publisher's portable successor to a native release. Each
    /// kind has its own identity, so this is never a plain update.
    pub fn moves_from(&self, old: &Self) -> bool {
        self.portable()
            && !old.portable()
            && self.publisher == old.publisher
            && self.repository == old.repository
            && self.id == old.id
            && self.newer(old)
    }
    fn newer(&self, old: &Self) -> bool {
        let numbers = |m: &Manifest| {
            m.version[1..].split('.').map(|v| v.parse::<u32>().expect("validated version")).collect::<Vec<_>>()
        };
        numbers(self) > numbers(old)
    }
    pub fn installed(&self) -> bool {
        self.previous.as_ref().is_some_and(|old| old.fingerprint == self.fingerprint)
    }
    /// Nothing is left for the person to decide before it opens.
    pub fn decided(&self) -> bool {
        self.handover.as_ref().is_none_or(|h| h.choice.is_some())
    }
    pub fn account(&self) -> &str {
        &self.identity
    }
    /// Names this panel's ordinary files: one publisher, repository and id.
    #[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
    pub fn data_account(&self) -> String {
        if self.portable() {
            return self.identity.clone();
        }
        let owner = [&self.publisher, self.repository.as_bytes(), b"\0", self.id.as_bytes()].concat();
        super::runtime::signed::hash(&[b"native-v1\0".as_slice(), &owner].concat())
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
                handover: None,
                encrypted: false,
                publisher: [0; 32],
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
