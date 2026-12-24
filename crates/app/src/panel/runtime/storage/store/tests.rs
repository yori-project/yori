use super::super::super::portable::samples::{release, run_alone, seal};
use super::*;
use crate::language::messages::extensions as says;
use crate::panel::{package::Source, protocol::Field};
use serde_json::json;
use std::{fs, os::unix::fs::PermissionsExt};

const STORY: &str = "panel::runtime::storage::store::tests::a_distribution_app_saves_ordinary_files";

/// The path a distributed app takes. No Keychain, network or real home.
#[test]
fn saved_data_is_private_separate_and_survives_restarts() {
    let home = std::env::temp_dir().join(format!("panel-store-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let (passed, said) = run_alone(STORY, None, &home);
    assert!(passed, "{said}");
    fs::remove_dir_all(home).unwrap();
}

fn panel(publisher: u8, change: impl FnOnce(&mut serde_json::Value)) -> Package {
    let mut manifest = release("v1.0.0");
    change(&mut manifest);
    let mut package = Package::verified(&seal(&manifest, publisher), Source::Signed, None).unwrap();
    package.grants.insert(Scope::Storage);
    package
}

fn open(package: &Package) -> (Store, Vec<Field>) {
    let (store, snapshot) = Store::open(package).unwrap();
    (store.unwrap(), snapshot.fields)
}

fn note(value: &str) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.fields.push(Field { id: 1, value: value.into() });
    snapshot
}

#[test]
#[ignore = "run by saved_data_is_private_separate_and_survives_restarts"]
fn a_distribution_app_saves_ordinary_files() {
    assert!(!crate::panel::fixture());
    let mine = panel(47, |_| ());
    let place = folder(&mine, Form::Plain);
    assert!(place.file_name().unwrap().to_string_lossy().starts_with("panel-data-"));

    let mut refused = mine.clone();
    refused.grants.clear();
    assert!(Store::open(&refused).unwrap().0.is_none() && !place.exists());

    let (store, fields) = open(&mine);
    assert!(fields.is_empty() && has_data(&mine) == Ok(false));
    assert_eq!(Store::open(&mine).err(), Some(says::open_elsewhere()));
    store.save(&note("first")).unwrap();
    store.save(&note("second")).unwrap();
    drop(store);
    let path = place.join(NOTES);
    let mode = |path: &std::path::Path| path.metadata().unwrap().permissions().mode() & 0o777;
    assert_eq!((mode(&place), mode(&path)), (0o700, 0o600));
    assert_eq!(open(&mine).1, note("second").fields);

    separate(&mine);
    damaged(&mine, &path);
    unreachable_vault();
    changed_since_review();
    two_copies(mine);
}

fn separate(mine: &Package) {
    let others = [
        panel(48, |_| ()),
        panel(47, |m| m["repository"] = json!("https://github.com/example/other")),
        panel(47, |m| m["id"] = json!("other")),
    ];
    for other in &others {
        assert!(open(other).1.is_empty());
        assert_ne!(folder(other, Form::Plain), folder(mine, Form::Plain));
        fs::copy(folder(mine, Form::Plain).join(NOTES), folder(other, Form::Plain).join(NOTES)).unwrap();
        assert_eq!(Store::open(other).err(), Some(says::saved_unreadable()), "another panel's file");
    }
}

fn damaged(mine: &Package, path: &std::path::Path) {
    let good = fs::read(path).unwrap();
    let text = String::from_utf8(good.clone()).unwrap();
    for bad in [
        "{}".to_owned(),
        text[..text.len() / 2].to_owned(),
        text.replace(r#""format":1"#, r#""format":2"#),
        text.replace(r#""api":4"#, r#""api":5"#),
        text.replace("second", r"\u0007"),
    ] {
        assert_ne!(bad, text);
        fs::write(path, &bad).unwrap();
        assert_eq!(Store::open(mine).err(), Some(says::saved_unreadable()), "{bad}");
        assert_eq!(fs::read(path).unwrap(), bad.as_bytes(), "left as it was");
    }
    fs::write(path, vec![b' '; MAX_FILE as usize + 1]).unwrap();
    assert!(Store::open(mine).is_err());
    fs::write(path, &good).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(Store::open(mine).is_err(), "open to other accounts");
    let elsewhere = path.with_file_name("elsewhere");
    fs::remove_file(path).unwrap();
    fs::write(&elsewhere, &good).unwrap();
    std::os::unix::fs::symlink(&elsewhere, path).unwrap();
    assert!(Store::open(mine).is_err(), "a link");
    fs::remove_file(path).unwrap();
    fs::write(path, &good).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(open(mine).1, note("second").fields);
}

/// Neither copy is preferred, opened or changed, and no key is asked for.
fn two_copies(mut mine: Package) {
    mine.encrypted = true;
    let mine = &mine;
    let vault = folder(mine, Form::Encrypted);
    drop(Directory::lock(vault.clone()).unwrap());
    fs::write(vault.join(vault::STATE), b"sealed").unwrap();
    assert_eq!(Store::open(mine).err(), Some(says::saved_twice()));
    assert_eq!(fs::read(vault.join(vault::STATE)).unwrap(), b"sealed");
}

/// A vault that cannot be looked at is not an absent one.
fn unreachable_vault() {
    let mine = panel(47, |m| m["id"] = json!("hidden"));
    let vault = folder(&mine, Form::Encrypted);
    drop(Directory::lock(vault.clone()).unwrap());
    fs::write(vault.join(vault::STATE), b"sealed").unwrap();
    let home = vault.parent().unwrap().to_owned();
    for (place, mode) in [(&vault, 0o000), (&home, 0o000)] {
        let before = place.metadata().unwrap().permissions();
        fs::set_permissions(place, fs::Permissions::from_mode(mode)).unwrap();
        let answers = (form(&mine), has_data(&mine), Store::open(&mine).err());
        fs::set_permissions(place, before).unwrap();
        assert_eq!(
            answers,
            (Err(says::saved_unchecked()), Err(says::saved_unchecked()), Some(says::saved_unchecked()))
        );
    }
    // Its copies may exist where names cannot be listed.
    fs::rename(vault.join(vault::STATE), vault.join("state.v2.kept-0")).unwrap();
    fs::set_permissions(&vault, fs::Permissions::from_mode(0o300)).unwrap();
    assert_eq!(form(&mine), Err(says::saved_unchecked()));
    fs::set_permissions(&vault, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(form(&mine), Ok(Form::Encrypted));
    assert!(!folder(&mine, Form::Plain).exists());
}

/// The review page named one place and the other is in use by now.
fn changed_since_review() {
    let mine = panel(47, |m| m["id"] = json!("reviewed"));
    let vault = folder(&mine, Form::Encrypted);
    drop(Directory::lock(vault.clone()).unwrap());
    fs::write(vault.join("state.v2.kept-0"), b"sealed").unwrap();
    assert_eq!(Store::open(&mine).err(), Some(says::review_again()));
    assert!(!folder(&mine, Form::Plain).exists());
    let mut vanished = panel(47, |m| m["id"] = json!("vanished"));
    vanished.encrypted = true;
    assert_eq!(Store::open(&vanished).err(), Some(says::review_again()));
    assert_eq!(has_data(&vanished), Ok(false));
}
