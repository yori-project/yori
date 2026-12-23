//! Tests of `usage.json`: made once, private, whole, and never brought back.

use super::*;
use yori_client::UsageId;

/// A scratch folder, gone with the test.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("yori-usage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn file(&self) -> UsageFile {
        UsageFile::at(self.0.join("usage.json"))
    }

    fn names(&self) -> Vec<String> {
        let entries = std::fs::read_dir(&self.0).unwrap();
        entries.map(|e| e.unwrap().file_name().into_string().unwrap()).collect()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn told(key: &str, n: u8) -> OwnedMachine {
    OwnedMachine { key: key.into(), told: Some(UsageId([n; ID_BYTES])), sessions: None }
}

#[test]
fn it_is_made_once_with_a_random_id_private_to_the_user() {
    let scratch = Scratch::new("made");
    let made = scratch.file().read_or_make().unwrap();
    assert!(is_id(made.install()), "{made:?}");
    assert_eq!(scratch.file().read_or_make().unwrap(), made, "kept");
    assert_eq!(scratch.names(), ["usage.json"]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        scratch.file().update(&made).unwrap();
        let mode = std::fs::metadata(scratch.0.join("usage.json")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    scratch.file().delete();
    assert_ne!(scratch.file().read_or_make().unwrap().install(), made.install());
}

#[test]
fn one_that_cant_be_read_is_replaced() {
    let id = "ab".repeat(ID_BYTES);
    let of = |format: u32, install: &str| format!(r#"{{"format":{format},"install":"{install}"}}"#);
    for text in ["{".into(), of(2, &id), of(1, "short"), of(1, &"AB".repeat(ID_BYTES))] {
        let scratch = Scratch::new("unreadable");
        std::fs::write(scratch.0.join("usage.json"), &text).unwrap();
        assert_eq!(scratch.file().read(), None, "{text}");
        let made = scratch.file().read_or_make().unwrap();
        assert_ne!(made.install(), id);
        assert_eq!(scratch.file().read(), Some(made));
    }
}

#[test]
fn nothing_learned_later_brings_back_a_deleted_file_or_changes_another_installs() {
    let scratch = Scratch::new("deleted");
    let file = scratch.file();
    let old = file.read_or_make().unwrap();
    file.delete();
    assert!(file.update(&old).is_err());
    file.note_reported(old.install(), UtcDay(1)).unwrap();
    assert_eq!(scratch.names(), [""; 0]);
    let new = file.read_or_make().unwrap();
    assert!(file.update(&old).is_err());
    file.note_reported(old.install(), UtcDay(1)).unwrap();
    assert_eq!(file.read(), Some(new.clone()));
    file.note_reported(new.install(), UtcDay(1)).unwrap();
    assert_eq!(file.read().unwrap().reported(), Some(UtcDay(1)));
}

#[test]
fn deleting_takes_what_a_write_cut_short_left_too() {
    let scratch = Scratch::new("cut-short");
    let file = scratch.file();
    let saved = file.read_or_make().unwrap();
    file.write_beside(&saved).unwrap();
    std::fs::write(scratch.0.join("layout.json"), "{}").unwrap();
    assert_eq!(scratch.names().len(), 3);
    file.delete();
    assert_eq!(scratch.names(), ["layout.json"]);
}

#[test]
fn a_machines_id_is_kept_until_it_is_no_longer_listed() {
    let mut saved = Saved::new().unwrap();
    saved.learn(&[told("a", 1), told("b", 2)], true);
    let quiet = |key: &str| OwnedMachine { told: None, ..told(key, 0) };
    saved.learn(&[quiet("a")], false);
    assert_eq!(saved.machine_id("b"), Some("02".repeat(ID_BYTES).as_str()), "the list isn't whole");
    saved.learn(&[quiet("a")], true);
    assert_eq!((saved.machine_id("a").is_some(), saved.machine_id("b")), (true, None));
}
