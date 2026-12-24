use super::super::{
    portable::samples::{native, release, run_alone, seal},
    storage::store::Form,
};
use super::*;
use crate::language::messages::extensions as says;
use crate::{
    panel::{
        package::{Scope, Source, TARGET},
        protocol::Field,
    },
    paths::Paths,
};
use serde_json::Value;
use std::{fs, path::PathBuf};

const PUBLISHER: u8 = 47;
const NATIVE_NOTE: &str = "written in the native panel";
const PORTABLE_NOTE: &str = "written in an earlier portable panel";

mod closing;
mod encrypted;
mod interrupted;
mod sandboxed;

/// Each story needs an app home of its own, so it runs in its own process.
#[test]
fn moving_from_native_to_portable() {
    for story in [
        "brought_notes_open_whenever_storage_is_first_allowed",
        "an_unconfirmed_move_changes_nothing",
        "two_sets_of_notes_are_never_merged_or_lost",
        "another_publisher_gets_nothing",
        "removal_ends_the_offer",
        "interrupted::a_failed_switch_changes_nothing",
        "interrupted::a_stop_before_the_switch_is_undone",
        "notes_saved_after_the_review_are_not_left_behind",
        "a_damaged_record_is_reported",
        "native_panels_of_one_repository_are_separate",
        "unreadable_notes_can_be_left_behind",
        "encrypted::encrypted_notes_leave_their_vault_only_by_choice",
        "encrypted::a_vault_keeps_its_own_panel_encrypted",
        "encrypted::a_vault_that_was_set_aside_never_becomes_an_ordinary_file",
    ] {
        let home = std::env::temp_dir().join(format!("handover-{}-{}", story.len(), std::process::id()));
        fs::create_dir(&home).unwrap();
        let (passed, said) = run_alone(&format!("panel::runtime::handover::tests::{story}"), Some(&home), &home);
        assert!(passed, "{said}");
        fs::remove_dir_all(home).unwrap();
    }
}

fn package(manifest: &Value, publisher: u8) -> Package {
    let mut package = Package::verified(&seal(manifest, publisher), Source::Fixture, None).unwrap();
    package.grants.insert(Scope::Storage);
    package
}

fn index() -> PathBuf {
    let home = Paths::from_env().app_home;
    let folders = fs::read_dir(home).unwrap().map(|entry| entry.unwrap().path());
    folders.into_iter().find(|path| path.file_name().unwrap().to_string_lossy().starts_with("fixture-index-")).unwrap()
}

/// Review `package` over what is installed, as the browser would.
fn review(mut package: Package, choice: Option<Notes>) -> Package {
    let installed = discovery::installed(&package.repository).unwrap();
    discovery::compared_with(&mut package, installed.as_ref()).unwrap();
    if let (Some(handover), Some(_)) = (&mut package.handover, choice) {
        handover.choice = choice;
    }
    package
}

fn install(package: &Package) -> Result<()> {
    discovery::activate(package, None).map(drop)
}

fn write(package: &Package, note: &str) {
    let (store, mut snapshot) = Store::open(package).unwrap();
    snapshot.fields = vec![Field { id: 1, value: note.into() }];
    store.unwrap().save(&snapshot).unwrap();
}

fn opened(package: &Package) -> Option<String> {
    Store::open(package).unwrap().1.fields.first().map(|field| field.value.clone())
}

fn installed_native() -> Package {
    let old = review(package(&native("v1.0.0", TARGET), PUBLISHER), None);
    install(&old).unwrap();
    write(&old, NATIVE_NOTE);
    old
}

fn file(package: &Package) -> PathBuf {
    store::folder(package, Form::Plain).join("notes.json")
}

fn saved(package: &Package) -> Vec<u8> {
    fs::read(file(package)).unwrap()
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn brought_notes_open_whenever_storage_is_first_allowed() {
    let old = installed_native();
    let before = saved(&old);
    let new = review(package(&release("v1.1.0"), PUBLISHER), Some(Notes::Bring));
    assert_eq!(
        new.handover.as_ref().unwrap(),
        &Handover { moving: true, native_notes: true, decrypts: false, own_notes: false, choice: Some(Notes::Bring) }
    );
    assert_eq!(opened(&new).as_deref(), Some(NATIVE_NOTE));
    install(&new).unwrap();
    // Nothing was saved yet, and a later update must not lose the offer.
    let update = review(package(&release("v1.2.0"), PUBLISHER), None);
    assert!(!update.handover.as_ref().unwrap().moving);
    install(&update).unwrap();
    let again = review(update, None);
    assert_eq!(opened(&again).as_deref(), Some(NATIVE_NOTE));
    write(&again, "");
    let emptied = review(again, None);
    assert!(emptied.handover.is_none(), "an emptied panel has notes of its own");
    assert_eq!(opened(&emptied).as_deref(), Some(""));
    assert_eq!(saved(&old), before);
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn an_unconfirmed_move_changes_nothing() {
    let old = installed_native();
    let before = (saved(&old), fs::read(index().join("manifest")).unwrap());
    let new = review(package(&release("v1.1.0"), PUBLISHER), None);
    assert_eq!(install(&new), Err(says::notes_undecided()));
    let mut skipped = new;
    skipped.handover = None;
    assert_eq!(install(&skipped), Err(says::notes_undecided()));
    assert_eq!((saved(&old), fs::read(index().join("manifest")).unwrap()), before);
    assert!(!index().join(REPLACED).exists() && !store::has_data(&skipped).unwrap());
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn two_sets_of_notes_are_never_merged_or_lost() {
    let earlier = package(&release("v0.9.0"), PUBLISHER);
    write(&earlier, PORTABLE_NOTE);
    let mine = saved(&earlier);
    let old = installed_native();
    let theirs = saved(&old);
    let leave = review(package(&release("v1.1.0"), PUBLISHER), Some(Notes::Leave));
    assert!(leave.handover.as_ref().unwrap().own_notes);
    assert_eq!(opened(&leave).as_deref(), Some(PORTABLE_NOTE));
    let bring = review(leave, Some(Notes::Bring));
    let (store, snapshot) = Store::open(&bring).unwrap();
    assert_eq!(snapshot.fields[0].value, NATIVE_NOTE);
    assert_eq!(saved(&bring), mine, "opening alone sets nothing aside");
    discovery::activate(&bring, store.as_ref()).unwrap();
    store.unwrap().save(&snapshot).unwrap();
    let copies = fs::read_dir(store::folder(&bring, Form::Plain)).unwrap().map(|entry| entry.unwrap().path());
    let kept: Vec<_> = copies.filter(|path| path.to_string_lossy().contains("notes.json.kept-")).collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(fs::read(&kept[0]).unwrap(), mine);
    assert_eq!(opened(&review(bring, None)).as_deref(), Some(NATIVE_NOTE));
    assert_eq!(saved(&old), theirs);
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn another_publisher_gets_nothing() {
    let old = installed_native();
    let other = review(package(&release("v1.1.0"), PUBLISHER + 1), Some(Notes::Bring));
    assert!(!other.moves_from(&old));
    assert!(other.handover.is_none());
    assert_eq!(opened(&other), None);
    assert!(install(&other).is_err());
    // Not even with a genuine record of the first publisher's release.
    discovery::remove(&old).unwrap();
    let other = review(other, None);
    install(&other).unwrap();
    fs::copy(copy_of(&old), index().join(REPLACED)).unwrap();
    assert!(review(other, None).handover.is_none());
}

fn copy_of(package: &Package) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = Paths::from_env().app_home.join("record");
    fs::write(&path, package.envelope()).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    path
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn removal_ends_the_offer() {
    let old = installed_native();
    let moved = review(package(&release("v1.1.0"), PUBLISHER), Some(Notes::Bring));
    install(&moved).unwrap();
    assert!(index().join(REPLACED).exists());
    discovery::remove(&moved).unwrap();
    assert!(!index().join(REPLACED).exists());
    let fresh = review(moved, None);
    assert!(fresh.handover.is_none());
    install(&fresh).unwrap();
    assert!(review(fresh, None).handover.is_none());
    // A record left by a stop between the two writes is dropped as well.
    discovery::remove(&package(&release("v1.1.0"), PUBLISHER)).unwrap();
    install(&review(old.clone(), None)).unwrap();
    fs::copy(copy_of(&old), index().join(REPLACED)).unwrap();
    fs::remove_file(index().join("manifest")).unwrap();
    let fresh = review(package(&release("v1.1.0"), PUBLISHER), None);
    install(&fresh).unwrap();
    assert!(review(fresh, None).handover.is_none());
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn notes_saved_after_the_review_are_not_left_behind() {
    let old = review(package(&native("v1.0.0", TARGET), PUBLISHER), None);
    install(&old).unwrap();
    let confirmed = review(package(&release("v1.1.0"), PUBLISHER), Some(Notes::Leave));
    assert!(!confirmed.handover.as_ref().unwrap().native_notes);
    discovery::still_reviewed(&confirmed).unwrap();
    write(&old, NATIVE_NOTE);
    assert_eq!(discovery::still_reviewed(&confirmed), Err(says::review_again()));
    assert!(review(confirmed, None).handover.unwrap().native_notes);
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn a_damaged_record_is_reported() {
    installed_native();
    let moved = review(package(&release("v1.1.0"), PUBLISHER), Some(Notes::Bring));
    install(&moved).unwrap();
    fs::write(index().join(REPLACED), b"damaged").unwrap();
    let mut again = moved.clone();
    assert_eq!(discovery::compared_with(&mut again, Some(&moved)), Err(says::notes_record_damaged()));
    discovery::remove(&moved).unwrap();
    install(&review(moved, None)).unwrap();
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn native_panels_of_one_repository_are_separate() {
    let first = installed_native();
    let mut manifest = native("v1.0.0", TARGET);
    manifest["id"] = "other".into();
    let second = package(&manifest, PUBLISHER);
    assert_ne!(file(&first), file(&second));
    assert_eq!(opened(&second), None);
    fs::copy(file(&first), file(&second)).unwrap();
    assert!(Store::open(&second).is_err(), "another panel's file");
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn unreadable_notes_can_be_left_behind() {
    let old = installed_native();
    let file = file(&old);
    fs::write(&file, b"damaged beyond reading").unwrap();
    let bring = review(package(&release("v1.1.0"), PUBLISHER), Some(Notes::Bring));
    assert_eq!(Store::open(&bring).err(), Some(says::notes_unreadable()));
    install(&bring).unwrap();
    assert_eq!(Store::open(&review(bring.clone(), None)).err(), Some(says::notes_unreadable()));
    let without = review(bring, Some(Notes::Leave));
    assert_eq!(opened(&without), None);
    write(&without, PORTABLE_NOTE);
    assert_eq!(opened(&review(without, None)).as_deref(), Some(PORTABLE_NOTE));
    assert_eq!(fs::read(file).unwrap(), b"damaged beyond reading");
}
