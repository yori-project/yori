use super::*;
use crate::config::tests::scratch;
use std::path::PathBuf;

const OLD: &str = r#"{ "format": 1, "root": { "type": "panes" } }"#;
const NEW: &str = r#"{ "format": 1, "root": { "type": "agents" } }"#;

fn file(over: Over) -> NewFile {
    NewFile { name: "work".into(), text: NEW.into(), over }
}

fn why(config: &Path, over: Over) -> String {
    write(config, &file(over)).unwrap_err().in_english()
}

/// A config folder with nothing in it, and where the layout's file goes.
fn folder(name: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(name);
    let path = dir.join("layouts/work/layout.json");
    (dir, path)
}

fn there(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn a_new_layout_is_written_whole_and_never_over_another() {
    let (dir, path) = folder("layout-new");
    write(&dir, &file(Over::Nothing)).unwrap();
    assert_eq!(there(&path), NEW);
    // An empty file is a file too.
    std::fs::write(&path, "").unwrap();
    assert_eq!(why(&dir, Over::Nothing), "There is a layout work already: nothing was written");
    assert_eq!(there(&path), "");
    assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "nothing is left beside it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_the_person_was_asked_about_goes_unless_it_changed_since() {
    let (dir, path) = folder("layout-replaced");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "edited since").unwrap();
    let asked = Over::Asked(Some(OLD.into()));
    let said = "the file of layout work changed as you were asked: nothing was written";
    assert_eq!(why(&dir, asked.clone()), said);
    assert_eq!(there(&path), "edited since");
    std::fs::write(&path, OLD).unwrap();
    write(&dir, &file(asked)).unwrap();
    assert_eq!(there(&path), NEW);
    std::fs::write(&path, "no layout, which no window shows").unwrap();
    write(&dir, &file(Over::Asked(None))).unwrap();
    assert_eq!(there(&path), NEW);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_is_neither_followed_nor_replaced() {
    let (dir, path) = folder("layout-write-link");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let private = dir.join("private");
    std::fs::write(&private, OLD).unwrap();
    std::os::unix::fs::symlink(&private, &path).unwrap();
    for over in [Over::Nothing, Over::Asked(None), Over::Asked(Some(OLD.into()))] {
        assert!(write(&dir, &file(over)).is_err());
        assert!(path.is_symlink());
        assert_eq!(there(&private), OLD);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn neither_layout_folder_can_redirect_a_new_file_or_a_replacement() {
    for link in ["layouts", "layouts/work"] {
        for over in [Over::Nothing, Over::Asked(None), Over::Asked(Some(OLD.into()))] {
            let (dir, path) = folder("layout-folder-link");
            let private = dir.join("private");
            let linked = dir.join(link);
            std::fs::create_dir_all(linked.parent().unwrap()).unwrap();
            std::fs::create_dir(&private).unwrap();
            std::os::unix::fs::symlink(&private, &linked).unwrap();
            if matches!(over, Over::Asked(_)) {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, OLD).unwrap();
            }
            assert!(write(&dir, &file(over.clone())).is_err(), "{link} {over:?}");
            match over {
                Over::Nothing => assert_eq!(std::fs::read_dir(private).unwrap().count(), 0),
                Over::Asked(_) => assert_eq!(there(&path), OLD),
            }
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}
