//! A private, single-writer directory. The snapshot includes all fields
//! so clearing a draft is different from never having saved one.
use super::Snapshot;
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

// The encryption envelope predates the API it now carries.
const STATE: &str = "state.v2";
const NONCE: usize = aead::NONCE_LEN;
const MAX_FILE: u64 = 2 * 1024 * 1024;
const REFUSED: &str = "cannot open private panel files";
const CORRUPT: &str = "cannot authenticate or restore saved panel";
pub(super) const BUSY: &str = "close the panel in the other window first";
const WRITE: &str = "cannot save panel changes";

pub(super) type Result<T> = std::result::Result<T, &'static str>;
pub(super) struct Directory {
    root: PathBuf,
    _lock: File,
}

impl Directory {
    pub fn lock(root: PathBuf) -> Result<Self> {
        let created = fs::DirBuilder::new().mode(0o700).create(&root);
        if let Err(e) = created
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(REFUSED);
        }
        let meta = root.symlink_metadata().map_err(|_| REFUSED)?;
        // SAFETY: geteuid has no arguments or side effects.
        if !meta.is_dir() || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 {
            return Err(REFUSED);
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(root.join("writer"))
            .map_err(|_| REFUSED)?;
        if !lock.metadata().map_err(|_| REFUSED)?.is_file() {
            return Err(REFUSED);
        }
        lock.try_lock().map_err(|why| match why {
            std::fs::TryLockError::WouldBlock => BUSY,
            std::fs::TryLockError::Error(_) => REFUSED,
        })?;
        Ok(Self { root, _lock: lock })
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let file =
            match OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(self.path(name))
            {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                result => result.map_err(|_| REFUSED)?,
            };
        let meta = file.metadata().map_err(|_| REFUSED)?;
        if !meta.is_file() || meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
            return Err(REFUSED);
        }
        let mut bytes = Vec::new();
        file.take(MAX_FILE + 1).read_to_end(&mut bytes).map_err(|_| REFUSED)?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(REFUSED);
        }
        Ok(Some(bytes))
    }

    pub fn replace(&self, name: &str, bytes: &[u8], mode: u32, check: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        let pending = self.path("pending");
        self.remove("pending")?;
        let mut file = OpenOptions::new().write(true).create_new(true).mode(mode).open(&pending).map_err(|_| WRITE)?;
        file.write_all(bytes).and_then(|_| file.sync_all()).map_err(|_| WRITE)?;
        drop(file);
        if let Err(e) = check(&pending) {
            self.remove("pending")?;
            return Err(e);
        }
        fs::rename(pending, self.path(name)).map_err(|_| WRITE)?;
        self.sync()
    }

    pub fn remove(&self, name: &str) -> Result<()> {
        match fs::remove_file(self.path(name)) {
            Ok(()) => self.sync(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(WRITE),
        }
    }

    fn sync(&self) -> Result<()> {
        File::open(&self.root).and_then(|f| f.sync_all()).map_err(|_| WRITE)
    }
}

pub(super) struct Vault {
    key: aead::LessSafeKey,
    context: String,
}

impl Vault {
    pub fn open(
        dir: &Directory,
        account: &str,
        key: impl FnOnce(bool) -> Result<Zeroizing<Vec<u8>>>,
    ) -> Result<(Self, Snapshot)> {
        let bytes = dir.read(STATE)?;
        let secret = key(bytes.is_some())?;
        let material = aead::UnboundKey::new(&aead::AES_256_GCM, &secret).map_err(|_| CORRUPT)?;
        let vault = Self { key: aead::LessSafeKey::new(material), context: format!("{account}:panel-v2") };
        let state = match bytes {
            None => Snapshot::default(),
            Some(bytes) => vault.decrypt(bytes)?,
        };
        Ok((vault, state))
    }

    fn decrypt(&self, bytes: Vec<u8>) -> Result<Snapshot> {
        let mut bytes = Zeroizing::new(bytes);
        let (nonce, ciphertext) = bytes.split_at_mut_checked(NONCE).ok_or(CORRUPT)?;
        let nonce = aead::Nonce::try_assume_unique_for_key(nonce).map_err(|_| CORRUPT)?;
        let clear =
            self.key.open_in_place(nonce, aead::Aad::from(self.context.as_bytes()), ciphertext).map_err(|_| CORRUPT)?;
        crate::panel::object::parse(clear).map_err(|_| CORRUPT)
    }

    pub fn save(&self, dir: &Directory, state: &Snapshot) -> Result<()> {
        self.seal(dir, serde_json::to_vec(state).map_err(|_| WRITE)?)
    }
    fn seal(&self, dir: &Directory, clear: Vec<u8>) -> Result<()> {
        let mut iv = [0; NONCE];
        SystemRandom::new().fill(&mut iv).map_err(|_| WRITE)?;
        let mut buf = Zeroizing::new(clear);
        self.key
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(iv),
                aead::Aad::from(self.context.as_bytes()),
                &mut *buf,
            )
            .map_err(|_| WRITE)?;
        let mut bytes = iv.to_vec();
        bytes.extend_from_slice(&buf);
        dir.replace(STATE, &bytes, 0o600, |_| Ok(()))
    }
}

pub(super) struct Store {
    directory: Directory,
    vault: Vault,
}
impl Store {
    pub fn open(package: &crate::panel::package::Package) -> Result<(Option<Self>, Snapshot)> {
        use crate::panel::package::Scope;
        if !package.grants.contains(&Scope::Storage) {
            return Ok((None, Snapshot::default()));
        }
        let prefix = if crate::panel::fixture() { "fixture-vault" } else { "panel-vault" };
        let account = package.account();
        let directory = Directory::lock(crate::paths::Paths::from_env().app_home.join(format!("{prefix}-{account}")))?;
        let (vault, state) = Vault::open(&directory, account, |existing| {
            #[cfg(feature = "harness")]
            if crate::panel::fixture() {
                return Ok(Zeroizing::new(vec![42; 32]));
            }
            #[cfg(target_os = "macos")]
            return super::mac::key(account, existing);
            #[cfg(target_os = "linux")]
            {
                let _ = existing;
                Err("Private storage is unavailable on Linux · reopen without it")
            }
        })?;
        Ok((Some(Self { directory, vault }), state))
    }
    pub fn save(&self, snapshot: &Snapshot) -> Result<()> {
        self.vault.save(&self.directory, snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_writer_authenticated_recovery_and_no_silent_reset() {
        let root = std::env::temp_dir().join(format!("yori-panel-test-{}", std::process::id()));
        assert!(!root.exists());
        let directory = Directory::lock(root.clone()).unwrap();
        assert!(Directory::lock(root.clone()).is_err());
        let key = |_| Ok(Zeroizing::new(vec![17; 32]));
        let (vault, mut state) = Vault::open(&directory, "sample/main", key).unwrap();
        state.fields.push(crate::panel::protocol::Field { id: 1, value: "draft\nbody".into() });
        state.state = "record".into();
        vault.save(&directory, &state).unwrap();
        let one = directory.read(STATE).unwrap().unwrap();
        assert!(!one.windows(5).any(|w| w == b"draft"));
        vault.save(&directory, &state).unwrap();
        assert_ne!(one, directory.read(STATE).unwrap().unwrap());
        assert!(directory.replace(STATE, b"bad", 0o600, |_| Err("reject")).is_err());
        drop(directory);
        let dir = Directory::lock(root.clone()).unwrap();
        assert_eq!(Vault::open(&dir, "sample/main", key).unwrap().1.fields, state.fields);
        assert!(Vault::open(&dir, "sample/main", |_| Ok(Zeroizing::new(vec![18; 32]))).is_err());
        assert!(
            Vault::open(&dir, "sample/main", |exists| {
                assert!(exists);
                Err("missing")
            })
            .is_err()
        );
        assert!(Vault::open(&dir, "sample/other", key).is_err());
        vault.seal(&dir, br#"{"title":"paper","text":"draft","state":"record"}"#.to_vec()).unwrap();
        let legacy = dir.read(STATE).unwrap().unwrap();
        for _ in 0..2 {
            assert!(Vault::open(&dir, "sample/main", key).is_err());
            assert_eq!(dir.read(STATE).unwrap().unwrap(), legacy);
        }
        vault.seal(&dir, br#"{"api":5,"fields":[],"state":"saved"}"#.to_vec()).unwrap();
        let newer = dir.read(STATE).unwrap().unwrap();
        assert!(Vault::open(&dir, "sample/main", key).unwrap().1.opening().is_err());
        assert_eq!(dir.read(STATE).unwrap().unwrap(), newer);
        let mut corrupt = one;
        corrupt[NONCE] ^= 1;
        fs::write(dir.path(STATE), &corrupt).unwrap();
        assert!(Vault::open(&dir, "sample/main", key).is_err());
        assert_eq!(dir.read(STATE).unwrap().unwrap(), corrupt);
        std::os::unix::fs::symlink(dir.path(STATE), dir.path("alias")).unwrap();
        assert!(dir.read("alias").is_err());
        drop(dir);
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn stalled_guest_close_preserves_the_draft_and_reaps_the_child() {
    use super::{BWRAP, Sandbox, next_action, opening};
    use crate::panel::{
        Session, Work, Workers,
        protocol::{API, Action, Field, Request},
    };
    use std::{
        sync::{Arc, mpsc},
        time::{Duration, Instant},
    };
    let root = std::env::temp_dir().join(format!("panel-drain-{}", std::process::id()));
    let directory = Directory::lock(root.clone()).unwrap();
    let key = |_| Ok(Zeroizing::new(vec![12; 32]));
    let (vault, mut current) = Vault::open(&directory, "example", key).unwrap();
    let (sender, requests) = mpsc::sync_channel(3);
    let fields = vec![Field { id: 1, value: "last accepted".into() }];
    let latest = super::Latest::default();
    *latest.lock().unwrap() = super::Draft::Queued(fields.clone());
    let (ready, started) = mpsc::channel();
    let (done, finished) = mpsc::channel();
    let mut session = Session { instance: Arc::new(()), sender: Some(sender), worker: None, latest: latest.clone() };
    session.worker = Some(std::thread::spawn(move || {
        let mut sandbox =
            Sandbox::launch(include_bytes!("../../../tests/fixtures/isolation-x86_64-unknown-linux-musl"), BWRAP)
                .unwrap();
        let mut store = Some(Store { directory, vault });
        assert!(matches!(
            next_action(&requests, &latest, &mut current, &mut store, || false),
            Ok(Some(Work::Submit(_)))
        ));
        ready.send(sandbox.0.id()).unwrap();
        let result = sandbox.exchange(b"stall\n", Instant::now() + Duration::from_millis(500));
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(opening(&requests).is_err());
        done.send(()).unwrap();
    }));
    assert!(session.send(Work::SaveDraft));
    let mut stage = session.submit(Work::Submit(Request {
        api: API,
        turn: 1,
        action: Action::Submit { id: 1 },
        fields: fields.clone(),
        state: String::new(),
    }));
    let mut workers = Workers::default();
    workers.track(&mut stage);
    let pid = started.recv_timeout(Duration::from_secs(5)).unwrap();
    let start = Instant::now();
    drop(stage);
    assert!(start.elapsed() < Duration::from_millis(200));
    workers.finish();
    finished.try_recv().unwrap();
    // SAFETY: nonblocking status check on our own child.
    assert_eq!(unsafe { libc::waitpid(pid as _, std::ptr::null_mut(), libc::WNOHANG) }, -1);
    assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::ECHILD));
    let directory = Directory::lock(root.clone()).unwrap();
    let (_, restored) = Vault::open(&directory, "example", key).unwrap();
    assert_eq!(restored.fields, fields);
    fs::remove_dir_all(root).unwrap();
}

#[cfg(test)]
#[test]
fn supervisor_stop_preserves_save_revoke_and_remove_order() {
    use crate::panel::{Session, Work, protocol::Field};
    use std::sync::mpsc;

    let root = std::env::temp_dir().join(format!("panel-stop-{}", std::process::id()));
    let key = |_| Ok(Zeroizing::new(vec![17; 32]));
    for revoke_first in [false, true] {
        let directory = Directory::lock(root.clone()).unwrap();
        let (vault, mut current) = Vault::open(&directory, "example", key).unwrap();
        let mut store = Some(Store { directory, vault });
        let (sender, requests) = mpsc::sync_channel(3);
        let session =
            Session { instance: Default::default(), sender: Some(sender), worker: None, latest: Default::default() };
        let fields = vec![Field { id: 1, value: "accepted".into() }];
        *session.latest.lock().unwrap() = super::Draft::Queued(fields.clone());
        if revoke_first {
            assert!(session.send(Work::RevokeStorage));
        }
        assert!(session.send(Work::SaveDraft));
        if !revoke_first {
            assert!(session.send(Work::RevokeStorage));
        }
        assert!(session.send(Work::Remove));
        let result = super::drain_stopped(&requests, &session.latest, &mut current, &mut store);
        assert!(matches!(result, Ok(Some(Work::Remove))));
        assert!(!session.send(Work::Remove));
        assert!(store.is_none());
        let directory = Directory::lock(root.clone()).unwrap();
        let (_, restored) = Vault::open(&directory, "example", key).unwrap();
        assert_eq!(restored.fields, if revoke_first { vec![] } else { fields });
        drop(directory);
        fs::remove_dir_all(&root).unwrap();
    }
}
