//! A move that fails or stops before the new release is installed.
use super::*;

/// A native panel and earlier portable notes, reviewed to bring the native ones.
fn bringing_over_earlier_notes() -> Package {
    let new = package(&release("v1.1.0"), PUBLISHER);
    write(&new, PORTABLE_NOTE);
    installed_native();
    review(new, Some(Notes::Bring))
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn a_failed_switch_changes_nothing() {
    let bring = bringing_over_earlier_notes();
    let (mine, manifest) = (saved(&bring), fs::read(index().join("manifest")).unwrap());
    // Each record in turn cannot be written, the installed manifest last.
    for name in [REPLACED, ASIDE, "manifest"] {
        let (path, before) = (index().join(name), index().join("before"));
        if name == "manifest" {
            fs::rename(&path, &before).unwrap();
        }
        fs::create_dir(&path).unwrap();
        let answer = match name {
            "manifest" => {
                let index = discovery::repository_index(&bring.repository).unwrap();
                let old = discovery::authentic(&fs::read(&before).unwrap()).unwrap();
                settle(&index, &bring, Some(&old), None).unwrap();
                assert!(!file(&bring).exists());
                assert!(index.replace("manifest", bring.envelope(), 0o600, |_| Ok(())).is_err());
                put_back(&index, &bring, None)
            }
            _ => {
                assert!(install(&bring).is_err());
                Ok(())
            }
        };
        answer.unwrap();
        fs::remove_dir(&path).unwrap();
        if name == "manifest" {
            fs::rename(&before, &path).unwrap();
        }
        assert_eq!((saved(&bring), fs::read(index().join("manifest")).unwrap()), (mine.clone(), manifest.clone()));
        assert!(review(bring.clone(), None).handover.unwrap().own_notes, "{name}");
    }
    install(&bring).unwrap();
}

#[test]
#[ignore = "run by moving_from_native_to_portable"]
fn a_stop_before_the_switch_is_undone() {
    let bring = bringing_over_earlier_notes();
    let mine = saved(&bring);
    let old = discovery::installed(&bring.repository).unwrap().unwrap();
    settle(&discovery::repository_index(&bring.repository).unwrap(), &bring, Some(&old), None).unwrap();
    assert!(!file(&bring).exists());
    let again = review(bring, None);
    assert!(again.handover.as_ref().unwrap().own_notes);
    assert_eq!(saved(&again), mine);
    assert!(!index().join(ASIDE).exists());
}
