//! Notes in a vault from before ordinary files.
use super::super::super::storage::vault::{STATE, Vault};
use super::*;
use crate::language::messages::extensions as says;

/// A native panel whose notes are in a vault from before ordinary files.
fn installed_encrypted() -> (Package, PathBuf) {
    let old = package(&native("v1.0.0", TARGET), PUBLISHER);
    encrypt(&old, NATIVE_NOTE);
    let old = review(old, None);
    install(&old).unwrap();
    let file = store::folder(&old, Form::Encrypted).join(STATE);
    (old, file)
}

fn encrypt(package: &Package, note: &str) {
    let directory = Directory::lock(store::folder(package, Form::Encrypted)).unwrap();
    let key = |_| Ok(zeroize::Zeroizing::new(vec![42; 32]));
    let (vault, mut snapshot) = Vault::open(&directory, package.account(), key).unwrap();
    snapshot.fields = vec![Field { id: 1, value: note.into() }];
    vault.save(&directory, &snapshot).unwrap();
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn encrypted_notes_leave_their_vault_only_by_choice() {
    let (old, vault) = installed_encrypted();
    let before = fs::read(&vault).unwrap();
    let asked = review(package(&release("v1.1.0"), PUBLISHER), None);
    let handover = asked.handover.as_ref().unwrap();
    assert!(handover.decrypts && handover.choice.is_none());
    assert_eq!(install(&asked), Err(says::notes_undecided()));

    let mut unaware = review(asked.clone(), Some(Notes::Bring));
    unaware.handover.as_mut().unwrap().decrypts = false;
    assert_eq!(
        Store::open(&unaware).err(),
        Some(says::review_again()),
        "chosen before the notes were known to be encrypted"
    );

    let mut bring = review(asked, Some(Notes::Bring));
    bring.grants.clear();
    install(&bring).unwrap();
    assert!(!store::has_data(&bring).unwrap(), "nothing is copied without permission to save");
    bring.grants.insert(Scope::Storage);
    let later = review(bring, None);
    assert!(!later.decided(), "allowing storage later is not the choice");
    assert_eq!(opened(&later), None);
    let chosen = review(later, Some(Notes::Bring));
    assert_eq!(opened(&chosen).as_deref(), Some(NATIVE_NOTE));
    write(&chosen, NATIVE_NOTE);
    assert!(String::from_utf8(saved(&chosen)).unwrap().contains(NATIVE_NOTE));
    assert_eq!(fs::read(&vault).unwrap(), before);
    assert_eq!(store::form(&old), Ok(Form::Encrypted));
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn a_vault_keeps_its_own_panel_encrypted() {
    let (old, vault) = installed_encrypted();
    let before = fs::read(&vault).unwrap();
    let again = review(old, None);
    assert_eq!(opened(&again).as_deref(), Some(NATIVE_NOTE));
    write(&again, "changed");
    assert_ne!(fs::read(&vault).unwrap(), before);
    assert_eq!(opened(&again).as_deref(), Some("changed"));
    assert!(!store::folder(&again, Form::Plain).exists());
    let mut told_otherwise = again;
    told_otherwise.encrypted = false;
    assert_eq!(Store::open(&told_otherwise).err(), Some(says::review_again()));
    // Bringing notes into a panel that has a vault does not decrypt them.
    let new = package(&release("v1.1.0"), PUBLISHER);
    encrypt(&new, PORTABLE_NOTE);
    let bring = review(new, Some(Notes::Bring));
    assert!(!bring.handover.as_ref().unwrap().decrypts);
    let (store, snapshot) = Store::open(&bring).unwrap();
    discovery::activate(&bring, store.as_ref()).unwrap();
    store.unwrap().save(&snapshot).unwrap();
    assert_eq!(opened(&review(bring.clone(), None)).as_deref(), Some("changed"));
    assert!(!store::folder(&bring, Form::Plain).exists());
}

/// The move is confirmed and the panel opened, then closed before a save.
#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn a_vault_that_was_set_aside_never_becomes_an_ordinary_file() {
    let (old, native_vault) = installed_encrypted();
    let native_before = fs::read(&native_vault).unwrap();
    let new = package(&release("v1.1.0"), PUBLISHER);
    encrypt(&new, PORTABLE_NOTE);
    let vault = store::folder(&new, Form::Encrypted);
    let mine = fs::read(vault.join(STATE)).unwrap();
    let bring = review(new, Some(Notes::Bring));
    let (store, _) = Store::open(&bring).unwrap();
    discovery::activate(&bring, store.as_ref()).unwrap();
    drop(store);
    assert!(!vault.join(STATE).exists());

    let again = review(bring, None);
    assert!(again.encrypted && !again.handover.as_ref().unwrap().decrypts);
    assert_eq!(opened(&again).as_deref(), Some(NATIVE_NOTE), "still waiting to be brought");
    let without = review(again, Some(Notes::Leave));
    assert_eq!(opened(&without), None);
    write(&without, "after the restart");
    assert!(!String::from_utf8_lossy(&fs::read(vault.join(STATE)).unwrap()).contains("restart"));
    assert_eq!(opened(&review(without.clone(), None)).as_deref(), Some("after the restart"));
    assert!(!store::folder(&without, Form::Plain).exists());
    let kept = fs::read_dir(&vault).unwrap().map(|entry| entry.unwrap().path());
    let kept: Vec<_> = kept.filter(|path| path.to_string_lossy().contains("state.v2.kept-")).collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(fs::read(&kept[0]).unwrap(), mine);
    assert_eq!(fs::read(native_vault).unwrap(), native_before);
    assert_eq!(store::form(&old), Ok(Form::Encrypted));
}
