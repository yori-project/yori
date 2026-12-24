use super::*;
use crate::language::messages::extensions as says;
use crate::panel::{
    protocol::Field,
    runtime::storage::{Directory, vault::Vault},
};
use security_framework::os::macos::keychain::CreateOptions;
use std::{fs, os::unix::fs::DirBuilderExt, path::PathBuf, process::Command};

#[test]
#[ignore = "creates and deletes a disposable macOS keychain, run separately on a Mac"]
fn encrypted_drafts_require_the_original_keychain_item() {
    let scratch = Scratch::create();
    let dir = Directory::lock(scratch.0.join("vault")).unwrap();
    let account = "sample/private";
    let open = || {
        let chain = SecKeychain::open(scratch.path()).unwrap();
        Vault::open(&dir, account, |existing| key_in(&chain, account, existing))
    };
    let (vault, mut snapshot) = open().unwrap();
    snapshot.fields.push(Field { id: 1, value: "Garden".into() });
    vault.save(&dir, &snapshot).unwrap();
    drop(vault);
    let encrypted = dir.read("state.v2").unwrap().unwrap();
    assert!(!encrypted.windows(6).any(|w| w == b"Garden"));
    assert_eq!(open().unwrap().1.fields, snapshot.fields);

    let chain = SecKeychain::open(scratch.path()).unwrap();
    let (_, item) = chain.find_generic_password(SERVICE, account).unwrap();
    item.delete();
    for _ in 0..2 {
        assert!(matches!(chain.find_generic_password(SERVICE, account), Err(e) if e.code() == NOT_FOUND));
        assert!(matches!(open(), Err(says::no_key())));
        assert!(dir.read("state.v2").unwrap().unwrap() == encrypted);
    }
    assert!(matches!(chain.find_generic_password(SERVICE, account), Err(e) if e.code() == NOT_FOUND));
}

struct Scratch(PathBuf);
impl Scratch {
    fn create() -> Self {
        let root = std::env::temp_dir().join(format!("panel-key-test-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let scratch = Self(root);
        let mut random = Zeroizing::new([0u8; 32]);
        SystemRandom::new().fill(&mut *random).unwrap();
        let password = Zeroizing::new(random.iter().map(|byte| format!("{byte:02x}")).collect::<String>());
        CreateOptions::new().password(&password).create(scratch.path()).unwrap();
        scratch
    }

    fn path(&self) -> PathBuf {
        self.0.join("scratch.keychain-db")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if self.path().exists() {
            let status = Command::new("/usr/bin/security").arg("delete-keychain").arg(self.path()).status().unwrap();
            assert!(status.success());
        }
        fs::remove_dir_all(&self.0).unwrap();
    }
}
