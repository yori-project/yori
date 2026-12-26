//! Reopening uses the local cache even offline. A failed verification is
//! never an instruction to fetch a replacement.
use super::{
    github,
    storage::{Directory, Result},
};
use crate::language::messages::extensions as says;
use std::path::Path;
#[cfg(any(test, target_os = "macos"))]
use std::path::PathBuf;

const EXECUTABLE: &str = "executable";
pub(super) const PROBE: &str = "yori-panel-probe";

use crate::panel::package::Package;
pub(super) fn directory(p: &Package) -> Result<Directory> {
    let prefix = if p.source.is_fixture() { "fixture" } else { "panel" };
    Directory::lock(crate::paths::Paths::from_env().app_home.join(format!("{prefix}-release-{}", p.fingerprint)))
}
#[cfg(target_os = "linux")]
pub(super) fn executable(package: &Package) -> Result<Vec<u8>> {
    let dir = directory(package)?;
    install(&dir, &package.digest, |_| github::download(package), |_| Ok(()))?;
    let bytes = dir.read(EXECUTABLE)?.ok_or_else(says::installed_unverified)?;
    github::verify(&bytes, &package.digest)?;
    Ok(bytes)
}
pub(super) fn install(
    dir: &Directory,
    pin: &str,
    fetch: impl FnOnce(&str) -> Result<Vec<u8>>,
    check: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    if let Some(bytes) = dir.read(EXECUTABLE)? {
        return github::verify(&bytes, pin);
    }
    let bytes = fetch(pin)?;
    github::verify(&bytes, pin)?;
    dir.replace(EXECUTABLE, &bytes, 0o500, check)
}

#[cfg(any(test, target_os = "macos"))]
pub(super) fn verified(dir: &Directory, pin: &str, check: impl FnOnce(&Path) -> Result<()>) -> Result<PathBuf> {
    let bytes = dir.read(EXECUTABLE)?.ok_or_else(says::installed_unverified)?;
    github::verify(&bytes, pin)?;
    let executable = dir.path(EXECUTABLE);
    check(&executable)?;
    Ok(executable)
}

pub(super) fn remove(dir: &Directory) -> Result<()> {
    super::portable::remove(dir)?;
    dir.remove(EXECUTABLE)?;
    dir.remove(PROBE)?;
    dir.remove("pending")
}

#[cfg(test)]
mod tests {
    use super::super::storage::vault::Vault;
    use super::*;
    use zeroize::Zeroizing;

    #[test]
    fn offline_reopen_rechecks_and_removal_keeps_encrypted_drafts() {
        let root = std::env::temp_dir().join(format!("yori-cache-test-{}", std::process::id()));
        assert!(!root.exists());
        let dir = Directory::lock(root.clone()).unwrap();
        let key = |_| Ok(Zeroizing::new(vec![31; 32]));
        let package = crate::panel::package::fixtures().remove(0);
        let pin = package.digest.as_str();
        let fetch = |_: &str| {
            Ok(std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(&package.asset))
                .unwrap())
        };
        let offline = |_: &str| panic!("unexpected download");
        assert!(install(&dir, pin, fetch, |_| Err(says::not_notarised())).is_err());
        assert!(dir.read(EXECUTABLE).unwrap().is_none());
        install(&dir, pin, fetch, |_| Ok(())).unwrap();
        let (vault, mut state) = Vault::open(&dir, package.account(), key).unwrap();
        state.fields.push(crate::panel::protocol::Field { id: 9, value: "unfinished\nwork".into() });
        vault.save(&dir, &state).unwrap();
        drop(dir);
        let dir = Directory::lock(root.clone()).unwrap();
        install(&dir, pin, offline, |_| panic!("replaced cached asset")).unwrap();
        assert!(verified(&dir, pin, |_| Err(says::not_notarised())).is_err());
        verified(&dir, pin, |_| Ok(())).unwrap();
        dir.replace(EXECUTABLE, b"wrong", 0o500, |_| Ok(())).unwrap();
        assert!(verified(&dir, pin, |_| Ok(())).is_err());
        assert!(install(&dir, pin, offline, |_| Ok(())).is_err());
        remove(&dir).unwrap();
        install(&dir, pin, fetch, |_| Ok(())).unwrap();
        assert_eq!(Vault::open(&dir, package.account(), key).unwrap().1.fields, state.fields);
        drop(dir);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn distinct_package_locks_caches_and_saved_records_are_independent() {
        let root = std::env::temp_dir().join(format!("yori-package-test-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let packages = crate::panel::package::fixtures();
        let dirs: Vec<_> = packages.iter().map(|p| Directory::lock(root.join(&p.id)).unwrap()).collect();
        let key = |_| Ok(Zeroizing::new(vec![42; 32]));
        for (package, dir) in packages.iter().zip(&dirs) {
            let bytes =
                std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(&package.asset))
                    .unwrap();
            install(dir, package.digest.as_str(), |_| Ok(bytes), |_| Ok(())).unwrap();
            let (vault, mut saved) = Vault::open(dir, package.account(), key).unwrap();
            saved.state = package.id.clone();
            vault.save(dir, &saved).unwrap();
        }
        assert!(verified(&dirs[0], packages[1].digest.as_str(), |_| Ok(())).is_err());
        assert!(Vault::open(&dirs[0], packages[1].account(), key).is_err());
        remove(&dirs[0]).unwrap();
        verified(&dirs[1], packages[1].digest.as_str(), |_| Ok(())).unwrap();
        assert_eq!(Vault::open(&dirs[1], packages[1].account(), key).unwrap().1.state, packages[1].id);
        drop(dirs);
        std::fs::remove_dir_all(root).unwrap();
    }
}
