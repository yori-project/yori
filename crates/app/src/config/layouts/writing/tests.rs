use super::*;
use crate::config::tests::scratch;
use std::path::PathBuf;

const OLD: &str = r#"{ "format": 1, "root": { "type": "panes" } }"#;
const NEW: &str = r#"{ "format": 1, "root": { "type": "agents" } }"#;

fn file(over: Over) -> NewFile {
    NewFile {
        edit: None,
        id: 1,
        source: None,
        name: crate::model::layouts::names::new_name("work").unwrap(),
        text: NEW.into(),
        changes: Vec::new().into(),
        over,
    }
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
    write(&dir, &file(Over::Inspect)).unwrap();
    assert_eq!(there(&path), NEW);
    // An empty file is a file too.
    std::fs::write(&path, "").unwrap();
    assert_eq!(write(&dir, &file(Over::Inspect)).unwrap(), CopyResult::Confirm("".into()));
    assert_eq!(there(&path), "");
    assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "nothing is left beside it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_the_person_was_asked_about_goes_unless_it_changed_since() {
    let (dir, path) = folder("layout-replaced");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "edited since").unwrap();
    let asked = Over::Asked(OLD.into());
    let said = "the file of layout work changed as you were asked: nothing was written";
    assert_eq!(why(&dir, asked.clone()), said);
    assert_eq!(there(&path), "edited since");
    std::fs::write(&path, OLD).unwrap();
    write(&dir, &file(asked)).unwrap();
    assert_eq!(there(&path), NEW);
    std::fs::write(&path, "inactive").unwrap();
    let CopyResult::Confirm(snapshot) = write(&dir, &file(Over::Inspect)).unwrap() else { panic!("not asked") };
    assert_eq!(&*snapshot, "inactive");
    std::fs::write(&path, "newer").unwrap();
    assert_eq!(why(&dir, Over::Asked(snapshot)), said);
    assert_eq!(there(&path), "newer");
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
    for over in [Over::Inspect, Over::Asked(OLD.into())] {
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
        for over in [Over::Inspect, Over::Asked(OLD.into())] {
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
                Over::Inspect => assert_eq!(std::fs::read_dir(private).unwrap().count(), 0),
                Over::Asked(_) => assert_eq!(there(&path), OLD),
            }
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}

#[test]
fn never_remove_an_unrelated_temporary_file() {
    let (config, path) = folder("layout-temp");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let temp = path.with_file_name(format!(".layout.json.{}.tmp", std::process::id()));
    std::fs::write(&temp, "unrelated").unwrap();
    write(&config, &file(Over::Inspect)).unwrap();
    assert_eq!(there(&temp), "unrelated");
    std::fs::remove_dir_all(config).unwrap();
}

#[test]
fn a_snapshot_requires_readable_bounded_utf8() {
    let (config, path) = folder("layout-unreadable");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    for bytes in [vec![255], vec![32; crate::model::layouts::MAX_FILE as usize + 1]] {
        std::fs::write(&path, &bytes).unwrap();
        assert!(write(&config, &file(Over::Inspect)).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
    std::fs::remove_dir_all(config).unwrap();
}

#[test]
fn a_file_created_after_staging_wins_for_layouts_and_references() {
    for name in [FILE, "guide-1.md", "layout-schema-1.json"] {
        let (config, _) = folder("layout-concurrent");
        let dir = Folder::layouts(&config).unwrap();
        let path = config.join(FOLDER).join(name);
        let temp = stage(&dir, NEW).unwrap();
        assert!(!path.exists());
        std::fs::write(&path, OLD).unwrap();
        assert_eq!(temp.install(name).unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(there(&path), OLD);
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        drop(dir);
        std::fs::remove_dir_all(config).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn swapping_a_directory_after_open_cannot_redirect_install_or_cleanup() {
    use std::os::unix::fs::symlink;
    let (config, path) = folder("layout-pinned");
    let layouts = Folder::layouts(&config).unwrap();
    let work = layouts.child("work").unwrap();
    let moved = config.join("moved");
    let outside = config.join("outside");
    std::fs::create_dir_all(outside.join("work")).unwrap();
    std::fs::rename(config.join(FOLDER), &moved).unwrap();
    symlink(&outside, config.join(FOLDER)).unwrap();
    std::fs::rename(moved.join("work"), moved.join("original")).unwrap();
    symlink(outside.join("work"), moved.join("work")).unwrap();
    stage(&layouts, NEW).unwrap().install("guide-1.md").unwrap();
    stage(&work, NEW).unwrap().install(FILE).unwrap();
    assert!(!path.exists());
    assert!(!outside.join("guide-1.md").exists());
    assert_eq!(there(&moved.join("original").join(FILE)), NEW);
    assert_eq!(there(&moved.join("guide-1.md")), NEW);
    std::fs::remove_dir_all(config).unwrap();
}

#[cfg(unix)]
#[test]
fn an_edit_between_final_validation_and_exchange_is_preserved() {
    let (config, path) = folder("layout-displaced");
    let dir = Folder::layouts(&config).unwrap().child("work").unwrap();
    std::fs::write(&path, OLD).unwrap();
    let temp = stage(&dir, NEW).unwrap();
    let old = dir.read(FILE).unwrap();
    std::fs::write(&path, "someone else's edit").unwrap();
    let recovery = temp.replace(old, OLD, assets::Pending::default()).unwrap().unwrap();
    assert_eq!(there(&path.with_file_name(recovery)), "someone else's edit");
    assert_eq!(there(&path), NEW);
    std::fs::remove_dir_all(config).unwrap();
}

#[test]
fn oversized_save_as_leaves_the_last_readable_file_untouched() {
    use crate::model::layouts::{Changed, MAX_FILE, Says};
    let (config, path) = folder("layout-too-big");
    let text = format!("{OLD}{}", " ".repeat(MAX_FILE as usize - OLD.len()));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, &text).unwrap();
    let mut request = file(Over::Asked(text.clone().into()));
    request.text = text.clone().into();
    request.changes = vec![Changed { node: "panes".into(), below: None, says: Says::Hidden(true) }].into();
    assert!(write(&config, &request).is_err());
    assert_eq!(there(&path), text);
    std::fs::remove_dir_all(config).unwrap();
}

#[test]
fn dropping_an_unfinished_reference_leaves_no_partial_file() {
    let (config, _) = folder("layout-partial");
    let dir = Folder::layouts(&config).unwrap();
    let staged = stage(&dir, "partial").unwrap();
    drop(staged);
    drop(dir);
    assert_eq!(std::fs::read_dir(config.join(FOLDER)).unwrap().count(), 0);
    supply(&config, "guide-1.md", NEW).unwrap();
    assert_eq!(there(&config.join(FOLDER).join("guide-1.md")), NEW);
    std::fs::remove_dir_all(config).unwrap();
}

#[cfg(unix)]
#[test]
fn a_replaced_temporary_entry_is_neither_installed_nor_cleaned_up() {
    let (config, path) = folder("layout-temp-replaced");
    let dir = Folder::layouts(&config).unwrap().child("work").unwrap();
    let staged = stage(&dir, NEW).unwrap();
    let temp = path.with_file_name(&staged.name);
    std::fs::remove_file(&temp).unwrap();
    std::fs::write(&temp, OLD).unwrap();
    assert!(staged.install(FILE).is_err());
    assert!(!path.exists());
    assert_eq!(there(&temp), OLD);
    std::fs::remove_dir_all(config).unwrap();
}

#[cfg(windows)]
#[test]
fn the_final_read_excludes_writers_and_directory_substitution() {
    let (config, path) = folder("layout-locked");
    let dir = Folder::layouts(&config).unwrap().child("work").unwrap();
    std::fs::write(&path, OLD).unwrap();
    let approved = dir.read(FILE).unwrap();
    assert!(std::fs::write(&path, NEW).is_err());
    assert!(std::fs::rename(path.parent().unwrap(), config.join("moved")).is_err());
    drop(approved);
    drop(dir);
    assert_eq!(there(&path), OLD);
    std::fs::remove_dir_all(config).unwrap();
}

#[test]
fn scene_duplicate_includes_both_pictures_faces_and_licence() {
    let (dir, path) = folder("scene-copy");
    let mut request = file(Over::Inspect);
    request.source = Some(crate::model::layouts::Folder::Scene);
    request.text = crate::model::layouts::shipped("scene").unwrap().1.into();
    write(&dir, &request).unwrap();
    for part in [
        "images/hills-day.svg",
        "images/hills-night.svg",
        "fonts/IBMPlexMono-OFL.txt",
        "fonts/IBMPlexMono-Regular.ttf",
        "fonts/IBMPlexMono-Bold.ttf",
        "fonts/IBMPlexMono-Italic.ttf",
        "fonts/IBMPlexMono-BoldItalic.ttf",
    ] {
        let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("layouts/scene").join(part);
        assert_eq!(std::fs::read(path.parent().unwrap().join(part)).unwrap(), std::fs::read(original).unwrap());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn late_licence_conflict_or_changed_snapshot_leaves_no_assets() {
    for changed in [false, true] {
        let (dir, path) = folder(if changed { "scene-race" } else { "scene-conflict" });
        let root = path.parent().unwrap();
        std::fs::create_dir_all(root.join("fonts")).unwrap();
        let mut request = file(if changed { Over::Asked(OLD.into()) } else { Over::Inspect });
        request.source = Some(crate::model::layouts::Folder::Scene);
        request.text = crate::model::layouts::shipped("scene").unwrap().1.into();
        let old = if changed { path.clone() } else { root.join("fonts/IBMPlexMono-OFL.txt") };
        std::fs::write(&old, "mine").unwrap();
        assert!(write(&dir, &request).is_err());
        assert_eq!(there(&old), "mine");
        assert!(!root.join(crate::model::layouts::scene::FONTS[0]).exists());
        assert!(!root.join("images/hills-night.svg").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_second_generation_copy_preserves_local_assets() {
    let (dir, path) = folder("second-copy");
    let mut request = file(Over::Inspect);
    request.source = Some(crate::model::layouts::Folder::Scene);
    request.text = crate::model::layouts::shipped("scene").unwrap().1.into();
    write(&dir, &request).unwrap();
    let original = path.parent().unwrap();
    request.source = Some(super::super::folder(original).unwrap());
    request.name = crate::model::layouts::names::new_name("another").unwrap();
    std::fs::write(original.join("images/hills-night.svg"), "<svg/>").unwrap();
    write(&dir, &request).unwrap();
    for (name, _) in crate::model::layouts::scene::ASSETS {
        assert_eq!(
            std::fs::read(original.join(name)).unwrap(),
            std::fs::read(dir.join("layouts/another").join(name)).unwrap()
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_late_publish_failure_removes_only_files_we_created() {
    let (dir, path) = folder("late-race");
    let root = Folder::layouts(&dir).unwrap().child("work").unwrap();
    let mut pending = assets::Pending::default();
    let source = crate::model::layouts::Folder::Scene;
    let layout = crate::model::layouts::read(crate::model::layouts::shipped("scene").unwrap().1).unwrap();
    pending.prepare(&root, Some(&source), &layout).unwrap();
    std::fs::write(&path, OLD).unwrap();
    assert!(pending.create(stage(&root, NEW).unwrap(), "work").is_err());
    drop(pending);
    assert_eq!(there(&path), OLD);
    assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_font_filename_without_an_extension_is_not_a_permitted_asset() {
    let (dir, path) = folder("copy-invalid-font");
    std::fs::create_dir_all(dir.join("source")).unwrap();
    std::fs::write(dir.join("source/ttf"), b"unrelated").unwrap();
    let mut request = file(Over::Inspect);
    request.source = Some(super::super::folder(&dir.join("source")).unwrap());
    request.text = r#"{"format":1,"root":{"type":"panes","look":{"terminal-font":{"file":"ttf"}}}}"#.into();
    assert!(write(&dir, &request).is_err());
    assert!(!path.parent().unwrap().exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn editor_requires_the_displayed_snapshot_and_never_installs_an_invalid_edit() {
    use editor::{Edit, Property};
    let (dir, path) = folder("layout-edit");
    write(&dir, &file(Over::Inspect)).unwrap();
    let mut request = file(Over::Asked(NEW.into()));
    request.edit = Some(Edit::Change { id: "agents".into(), field: Property::Fixed(100.), below: None });
    assert!(write(&dir, &request).is_err());
    assert_eq!(there(&path), NEW);
    request.edit = Some(Edit::Change { id: "agents".into(), field: Property::Lists(editor::Agents::All), below: None });
    std::fs::write(&path, OLD).unwrap();
    assert!(write(&dir, &request).is_err());
    assert_eq!(there(&path), OLD);
    std::fs::remove_dir_all(&dir).unwrap();
}
