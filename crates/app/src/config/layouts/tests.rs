use super::*;
use crate::config::tests::{mkfifo, paths_in, scratch, within};
use crate::config::{Config, Last, Notice};
use crate::model::keymap::Platform;
use crate::model::layouts::FILE;
use std::os::unix::fs::symlink;
use std::time::Duration;

fn text(path: &Path) -> Result<String, Wrong> {
    text_in(&open_folder(path)?)
}

const PANES: &str = r#"{ "format": 1, "root": { "type": "panes" } }"#;
const AGENTS: &str = r#"{ "format": 1, "root": { "type": "agents" } }"#;

/// The layout `name` in the config folder `dir`, saying `text`.
fn write(dir: &Path, name: &str, text: impl AsRef<[u8]>) -> PathBuf {
    let folder = dir.join(FOLDER).join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(FILE), text).unwrap();
    folder
}

fn using(names: &[&str]) -> Found {
    let mut found = Found::default();
    found.use_only(names.iter().map(|name| (*name).to_string()).collect());
    found
}

/// What is wrong with the layout in `folder`, which is said without waiting.
fn wrong(folder: &Path) -> &'static str {
    let folder = folder.to_path_buf();
    within(move || text(&folder)).unwrap_err().kind
}

#[test]
fn only_a_regular_file_in_the_layouts_own_folder_is_read() {
    let dir = scratch("layout-open");
    let folder = write(&dir, "work", PANES);
    let file = folder.join(FILE);
    assert_eq!(text(&folder).unwrap(), PANES);
    // The folder may be a link, as people keep theirs elsewhere.
    symlink(&folder, dir.join(FOLDER).join("linked")).unwrap();
    assert_eq!(text(&dir.join(FOLDER).join("linked")).unwrap(), PANES);

    std::fs::write(dir.join("private"), PANES).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(wrong(&folder), "missing-file");
    symlink(dir.join("private"), &file).unwrap();
    assert_eq!(wrong(&folder), "link", "never read through a link");
    std::fs::remove_file(&file).unwrap();
    mkfifo(&file);
    assert_eq!(wrong(&folder), "not-a-file", "nor waited on");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert_eq!(wrong(&folder), "not-a-file");
    mkfifo(&dir.join("pipe"));
    assert_eq!(wrong(&dir.join("pipe")), "unreadable", "a pipe where the folder should be");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_is_read_up_to_its_bound_and_only_as_text() {
    let dir = scratch("layout-size");
    let folder = write(&dir, "work", vec![b' '; MAX_FILE as usize]);
    assert_eq!(text(&folder).unwrap().len() as u64, MAX_FILE);
    write(&dir, "work", vec![b' '; MAX_FILE as usize + 1]);
    assert_eq!(wrong(&folder), "too-big");
    write(&dir, "work", [0xff, 0xfe]);
    assert_eq!(wrong(&folder), "not-utf-8");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_is_a_layout_by_its_name_and_the_first_of_two_alike_is_used() {
    let dir = scratch("layout-names");
    let long = "a".repeat(65);
    for name in ["Work", "work", ".git", "yori", "Focus", "with\u{202e}turn", &long, "日本 語"] {
        write(&dir, name, PANES);
    }
    let two_alike_on_disk = std::fs::read_dir(dir.join(FOLDER))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().eq_ignore_ascii_case("work"))
        .count()
        == 2;
    std::fs::write(dir.join(FOLDER).join("guide-1.md"), "").unwrap();
    let mut problems = Vec::new();
    let found = load(&dir, &using(&["wOrK", "work"]), &mut problems);
    assert_eq!(found.files.len(), 1);
    assert_eq!(found.files[0].name, "Work");
    assert_eq!(found.names, ["Work", "日本 語"]);
    assert!(found.file("WORK").unwrap().says.is_ok(), "by any case");
    let said: Vec<String> = problems.iter().map(Said::in_english).collect();
    if two_alike_on_disk {
        assert_eq!(said.len(), 5, "{said:?}");
        assert!(said.iter().any(|said| said.contains("work") && said.contains("`Work`")), "{said:?}");
    } else {
        // Case-insensitive filesystems collapse `Work` and `work` into one directory.
        assert_eq!(said.len(), 4, "{said:?}");
        let duplicate = why_not("work", &[String::from("Work")]).unwrap_err().in_english();
        assert!(duplicate.contains("work") && duplicate.contains("`Work`"), "{duplicate}");
    }
    assert!(said.iter().all(|said| !said.contains('\u{202e}')), "{said:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_layouts_in_use_are_read_and_the_same_text_is_gone_through_once() {
    let dir = scratch("layout-in-use");
    write(&dir, "work", PANES);
    write(&dir, "home", "not JSON");
    let first = load(&dir, &using(&["work", "gone"]), &mut Vec::new());
    assert_eq!(first.names, ["home", "work"]);
    let read: Vec<&str> = first.files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(read, ["work", "gone"]);
    assert_eq!(first.file("gone").unwrap().says.as_ref().unwrap_err().wrong.kind, "missing-file");
    let again = load(&dir, &first, &mut Vec::new());
    let layout = |found: &Found| found.file("work").unwrap().says.clone().unwrap();
    assert!(Arc::ptr_eq(&layout(&first), &layout(&again)));
    write(&dir, "work", AGENTS);
    assert_ne!(layout(&load(&dir, &again, &mut Vec::new())), layout(&first));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_passed_over_is_a_problem_to_read_and_the_rest_is_counted() {
    let dir = scratch("layout-notices");
    let fields: String = (0..9).map(|n| format!(r#", "x{n}": 1"#)).collect();
    write(&dir, "work", format!(r#"{{ "format": 1, "root": {{ "type": "panes"{fields} }} }}"#));
    let mut problems = Vec::new();
    let found = load(&dir, &using(&["work"]), &mut problems);
    assert!(problems.is_empty());
    let layout = found.file("work").unwrap().says.as_ref().unwrap();
    let failure = Said::AsSent("missing picture".into());
    let problems = layout.problems("work", [failure.clone(), failure.clone()].into_iter());
    let one = read(PANES).unwrap().problems("work", [failure.clone(), failure].into_iter());
    assert_eq!(one.len(), 1);
    assert!(one[0].in_english().contains("layouts/work/layout.json"));
    let said: Vec<String> = problems.iter().map(Said::in_english).collect();
    assert_eq!(said.len(), 6, "{said:?}");
    assert_eq!(said[0], "`x0` in layout work, line 1, isn't a field this Yori knows");
    assert_eq!(said[5], "layout work: and 5 more notices");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_layout_in_use_is_read_again_as_soon_as_it_is_saved() {
    let dir = scratch("layout-watch");
    let folder = write(&dir, "work", PANES);
    let (tx, rx) = std::sync::mpsc::channel();
    let config = Config::start(paths_in(&dir), Platform::Mac, Last::default(), move |notice| {
        let _ = tx.send(notice);
    })
    .unwrap();
    let kind = |found: &Found| match found.file("work").map(|file| &file.says) {
        Some(Ok(layout)) => {
            if **layout == read(PANES).unwrap() {
                "panes"
            } else {
                "agents"
            }
        }
        Some(Err(mistake)) => mistake.wrong.kind,
        None => "not in use",
    };
    // The last read of any number, however many the system tells of.
    let until = |wanted: &str| loop {
        match rx.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| panic!("never {wanted}")) {
            Notice::Loaded(loaded) if kind(&loaded.layouts) == wanted => return,
            _ => {}
        }
    };
    until("not in use");
    assert!(config.use_layouts(vec!["work".into()]));
    until("panes");
    std::fs::write(folder.join(FILE), AGENTS).unwrap();
    until("agents");
    // As most editors save: beside it, then over it.
    std::fs::write(folder.join("new"), "{").unwrap();
    std::fs::rename(folder.join("new"), folder.join(FILE)).unwrap();
    until("not-json");
    std::fs::remove_dir_all(&folder).unwrap();
    until("missing-file");
    write(&dir, "work", PANES);
    until("panes");
    drop(config);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn launch_refreshes_regular_layout_references_and_never_touches_links() {
    let dir = scratch("layout-reference");
    let start = || drop(Config::start(paths_in(&dir), Platform::Mac, Last::default(), |_| {}).unwrap());
    let schema = dir.join("layouts/layout-schema-1.json");
    let guide = dir.join("layouts/guide-1.md");
    start();
    assert_eq!(std::fs::read_to_string(&schema).unwrap(), include_str!("../../../layouts/layout-schema-1.json"));
    assert!(std::fs::read_to_string(&guide).unwrap().contains("panes"));
    std::fs::write(&guide, "stale guide").unwrap();
    std::fs::remove_file(&schema).unwrap();
    start();
    assert!(schema.is_file());
    assert_eq!(std::fs::read_to_string(&guide).unwrap(), include_str!("../../../layouts/guide-1.md"));
    std::fs::remove_file(&schema).unwrap();
    symlink(dir.join("private"), &schema).unwrap();
    start();
    assert!(!dir.join("private").exists() && schema.is_symlink());
}

#[test]
fn accepted_pictures_stay_in_the_open_folder_when_its_name_is_replaced() {
    use crate::config::layout_files::{self, ReadPicture};
    let dir = scratch("layout-replaced");
    let folder = write(&dir, "work", PANES);
    std::fs::write(folder.join("sky"), b"accepted").unwrap();
    let first = load(&dir, &using(&["work"]), &mut Vec::new());
    let root = first.file("work").unwrap().folder.as_ref().unwrap();
    std::fs::rename(&folder, dir.join("old")).unwrap();
    let other = dir.join("other");
    std::fs::create_dir(&other).unwrap();
    std::fs::write(other.join("sky"), b"unrelated").unwrap();
    std::fs::write(other.join(FILE), "{").unwrap();
    symlink(&other, &folder).unwrap();
    let failed = load(&dir, &first, &mut Vec::new());
    assert!(failed.file("work").unwrap().folder.is_none());
    let ReadPicture::Bytes(_, bytes) = layout_files::read(root, "sky", None).unwrap() else { panic!() };
    assert_eq!(bytes, b"accepted");
    std::fs::write(other.join(FILE), PANES).unwrap();
    let again = load(&dir, &first, &mut Vec::new());
    assert_ne!(again.file("work").unwrap().folder.as_ref().unwrap(), root);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn checking_a_named_layout_never_follows_a_link_under_config() {
    let config = scratch("layout-check");
    let dir = config.join(FOLDER);
    let folder = write(&config, "desk", PANES);
    assert_eq!(text_for_check(&config, "DESK").unwrap(), ("desk".into(), PANES.into()));
    for name in ["", "..", ".private", "../desk", "/desk", "desk/other", "glass"] {
        assert!(text_for_check(&config, name).is_err(), "{name}");
    }
    symlink(&folder, dir.join("linked")).unwrap();
    assert_eq!(text_for_check(&config, "linked").unwrap_err().kind, "missing-file");
    std::fs::rename(folder.join(FILE), folder.join("target")).unwrap();
    symlink("target", folder.join(FILE)).unwrap();
    assert!(text_for_check(&config, "desk").is_err());
    write(&config, "other", PANES);
    std::fs::rename(&dir, config.join("moved")).unwrap();
    symlink("moved", dir).unwrap();
    assert!(text_for_check(&config, "other").is_err());
    std::fs::remove_dir_all(config).unwrap();
}
