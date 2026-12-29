use super::settings_file::set;
use super::*;
use crate::model::settings;
use crate::model::snippets::{FILE, Text};
use std::path::PathBuf;
use std::time::Instant;

pub(super) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yori-config-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_write_replaces_the_file_whole_and_keeps_a_link_and_its_permissions() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = scratch("write");
    let real = dir.join("dotfiles");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("settings.toml"), "# mine\n").unwrap();
    std::fs::set_permissions(real.join("settings.toml"), std::fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(real.join("settings.toml"), dir.join("settings.toml")).unwrap();
    set(&dir.join("settings.toml"), "theme", &toml::Value::String("light".into())).unwrap();
    assert!(std::fs::symlink_metadata(dir.join("settings.toml")).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(real.join("settings.toml")).unwrap(), "# mine\ntheme = \"light\"\n");
    let mode = std::fs::metadata(real.join("settings.toml")).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    // Nothing left beside it.
    let left: Vec<_> = std::fs::read_dir(&real).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
    assert_eq!(left.len(), 1, "{left:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_isnt_toml_is_never_written_over() {
    let dir = scratch("broken");
    std::fs::write(dir.join("settings.toml"), "theme = \"li").unwrap();
    let err = set(&dir.join("settings.toml"), "theme", &toml::Value::String("dark".into())).unwrap_err().in_english();
    assert!(err.starts_with("settings.toml line 1:"), "{err}");
    assert_eq!(std::fs::read_to_string(dir.join("settings.toml")).unwrap(), "theme = \"li");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reading_is_bounded_and_a_broken_file_keeps_what_applied() {
    let dir = scratch("read");
    let paths = Paths { yori_home: dir.clone(), app_home: dir.clone(), config: dir.clone(), home: None };
    std::fs::write(dir.join("settings.toml"), "x".repeat(MAX_FILE as usize + 10)).unwrap();
    let last = Last { settings: Settings { ui_font_size: 15.0, ..Settings::default() }, ..Last::default() };
    let loaded = load(&paths, Platform::Mac, &last);
    assert_eq!(loaded.settings, last.settings.of_an_unread_file());
    assert_eq!(loaded.settings.ui_font_size, 15.0);
    assert!(loaded.problems[0].in_english().contains("isn't read"), "{:?}", loaded.problems);
    // Themes: listed by file, Yori's own names refused.
    std::fs::create_dir_all(dir.join("themes")).unwrap();
    std::fs::write(dir.join("themes/mine.toml"), "name = \"Mine\"\n").unwrap();
    std::fs::write(dir.join("themes/plain.toml"), "[ui]\naccent = \"#5AA9FF\"\n").unwrap();
    std::fs::write(dir.join("themes/dark.toml"), "").unwrap();
    std::fs::remove_file(dir.join("settings.toml")).unwrap();
    let loaded = load(&paths, Platform::Mac, &last);
    assert_eq!(loaded.settings, Settings::default(), "no file: the defaults");
    let names: Vec<(&str, &str)> = loaded.themes.iter().map(|t| (t.id.as_str(), t.theme.name.as_str())).collect();
    assert_eq!(names, [("mine", "Mine"), ("plain", "plain")]);
    std::fs::write(dir.join("themes/long.toml"), format!("name = \"{}\\nX\"\n", "a".repeat(500))).unwrap();
    let loaded = load(&paths, Platform::Mac, &last);
    let long = loaded.themes.iter().find(|t| t.id == "long").unwrap();
    assert_eq!(long.theme.name, "a".repeat(MAX_THEME_NAME), "cut, and no line break");
    assert!(loaded.problems.iter().any(|p| p.in_english().starts_with("themes/dark.toml")), "{:?}", loaded.problems);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `f` on a thread of its own, which must finish within 5 s: a read
/// that blocks fails the test instead of hanging it.
pub(super) fn within<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(5)).expect("it blocked")
}

pub(super) fn mkfifo(path: &Path) {
    let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: a NUL-terminated path.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0, "{}", std::io::Error::last_os_error());
}

#[test]
fn a_fifo_a_folder_or_a_device_is_never_waited_on_or_read() {
    for (name, kind) in [
        ("settings.toml", "fifo"),
        ("keys.toml", "fifo"),
        ("themes/x.toml", "fifo"),
        ("settings.toml", "folder"),
        ("keys.toml", "folder"),
        ("themes/x.toml", "folder"),
        ("settings.toml", "device"),
        ("keys.toml", "device"),
        ("themes/x.toml", "device"),
    ] {
        let dir = scratch(&format!("odd-{}-{kind}", name.replace('/', "-")));
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        let path = dir.join(name);
        match kind {
            "fifo" => mkfifo(&path),
            "folder" => std::fs::create_dir(&path).unwrap(),
            _ => std::os::unix::fs::symlink("/dev/zero", &path).unwrap(),
        }
        let paths = Paths { yori_home: dir.clone(), app_home: dir.clone(), config: dir.clone(), home: None };
        let last = Last { settings: Settings { ui_font_size: 15.0, ..Settings::default() }, ..Last::default() };
        let (p, l) = (paths.clone(), last.clone());
        let loaded = within(move || load(&p, Platform::Mac, &l));
        let file = name.trim_start_matches("themes/");
        assert!(
            loaded
                .problems
                .iter()
                .any(|p| p.in_english().contains(file) && p.in_english().contains("isn't a regular file")),
            "{name} ({kind}): {:?}",
            loaded.problems
        );
        if name == "settings.toml" {
            assert_eq!(loaded.settings, last.settings.of_an_unread_file(), "{kind}: what applied stays");
        }
        assert!(loaded.themes.is_empty());
        // The thread reads it too, and stops when dropped: quitting never hangs.
        within(move || {
            let config = Config::start(paths, Platform::Mac, last, |_| {}).unwrap();
            let _ = config.set("theme", toml::Value::String("light".into()));
            drop(config);
        });
        // The form never writes over it.
        if name == "settings.toml" {
            assert!(within(move || set(&path, "theme", &toml::Value::String("light".into()))).is_err());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_thread_hears_a_hand_edit_and_saves_a_change() {
    let dir = scratch("thread");
    let paths = Paths { yori_home: dir.clone(), app_home: dir.clone(), config: dir.clone(), home: None };
    let (tx, rx) = mpsc::channel();
    let config = Config::start(paths, Platform::Mac, Last::default(), move |n| {
        let _ = tx.send(n);
    })
    .unwrap();
    let wait = |rx: &mpsc::Receiver<Notice>| rx.recv_timeout(Duration::from_secs(5)).expect("a notice in time");
    // The first read, at the start.
    let Notice::Loaded(loaded) = wait(&rx) else { panic!("not a read") };
    assert_eq!(loaded.settings, Settings::default());
    std::fs::write(dir.join("settings.toml"), "ui_font_size = 15\n").unwrap();
    let Notice::Loaded(loaded) = wait(&rx) else { panic!("not a read") };
    assert_eq!(loaded.settings.ui_font_size, 15.0);
    let first = config.set("cursor_style", toml::Value::String("bar".into())).unwrap();
    let second = config.set("cursor_blink", toml::Value::Boolean(false)).unwrap();
    assert_ne!(first, second);
    // Each write's own read, then its "saved", by its id, in order.
    let mut saved = Vec::new();
    while saved.len() < 2 {
        match wait(&rx) {
            Notice::Loaded(l) => assert_eq!(l.settings.cursor_style, settings::CursorStyle::Bar),
            Notice::Saved { id, result } => {
                result.unwrap();
                saved.push(id);
            }
            _ => panic!("nothing else was asked"),
        }
    }
    assert_eq!(saved, [first, second]);
    assert_eq!(
        std::fs::read_to_string(dir.join("settings.toml")).unwrap(),
        "ui_font_size = 15\ncursor_style = \"bar\"\ncursor_blink = false\n"
    );
    drop(config);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_link_to_a_file_that_isnt_there_leaves_usage_reports_unknown() {
    let dir = scratch("dangling");
    let config = dir.join("config");
    let paths = Paths { yori_home: dir.clone(), app_home: dir.clone(), config: config.clone(), home: None };
    let usage_reports = || load(&paths, Platform::Mac, &Last::default()).settings.usage_reports;
    assert_eq!(usage_reports(), UsageReports::LeftOut, "no file was ever written");
    std::fs::create_dir_all(&config).unwrap();
    std::os::unix::fs::symlink(dir.join("dotfiles/settings.toml"), config.join("settings.toml")).unwrap();
    assert_eq!(usage_reports(), UsageReports::Unknown, "the file is a link to nothing");
    std::fs::create_dir_all(dir.join("dotfiles")).unwrap();
    std::fs::write(dir.join("dotfiles/settings.toml"), "usage_reports = false\n").unwrap();
    assert_eq!(usage_reports(), UsageReports::Off, "and once it is there, it is read");
    std::fs::remove_dir_all(&config).unwrap();
    std::os::unix::fs::symlink(dir.join("not mounted"), &config).unwrap();
    assert_eq!(usage_reports(), UsageReports::Unknown, "the folder is a link to nothing");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the thread says of usage reports, each read in turn.
fn heard_usage_reports(rx: &mpsc::Receiver<Notice>) -> UsageReports {
    match rx.recv_timeout(Duration::from_secs(5)).expect("a read in time") {
        Notice::Loaded(loaded) => loaded.settings.usage_reports,
        Notice::UsageReports(confirmed) => confirmed,
        _ => panic!("nothing was asked"),
    }
}

#[test]
fn usage_reports_left_out_are_on_once_the_thread_has_read_that_again() {
    let dir = scratch("confirm");
    let paths = Paths { yori_home: dir.clone(), app_home: dir.clone(), config: dir.clone(), home: None };
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    let after = Duration::from_millis(600);
    let config = Config::confirming_after(after, paths, Platform::Mac, Last::default(), move |n| {
        let _ = tx.send(n);
    })
    .unwrap();
    // A new person, with no file: on by itself, nothing changed or asked.
    assert_eq!(heard_usage_reports(&rx), UsageReports::LeftOut);
    config.reload();
    assert_eq!(heard_usage_reports(&rx), UsageReports::LeftOut, "the window's own read is no sooner");
    assert_eq!(heard_usage_reports(&rx), UsageReports::On);
    assert!(start.elapsed() >= after);
    // Off, and the file then gone for less than that: never on.
    std::fs::write(dir.join("new"), "usage_reports = false\n").unwrap();
    std::fs::rename(dir.join("new"), dir.join("settings.toml")).unwrap();
    while heard_usage_reports(&rx) != UsageReports::Off {}
    std::fs::rename(dir.join("settings.toml"), dir.join("aside")).unwrap();
    while heard_usage_reports(&rx) != UsageReports::LeftOut {}
    std::fs::rename(dir.join("aside"), dir.join("settings.toml")).unwrap();
    assert_eq!(heard_usage_reports(&rx), UsageReports::Off);
    assert!(rx.recv_timeout(2 * after).is_err(), "nothing is left to confirm");
    drop(config);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Confirming them tells the window of them alone: the whole folder told
/// again is a frame drawn by an app nobody is using.
#[test]
fn confirming_usage_reports_tells_nothing_else_unless_the_file_changed() {
    let dir = scratch("confirm-alone");
    let (tx, rx) = mpsc::channel();
    let after = Duration::from_millis(300);
    let config = Config::confirming_after(after, paths_in(&dir), Platform::Mac, Last::default(), move |n| {
        let _ = tx.send(n);
    })
    .unwrap();
    let heard = || rx.recv_timeout(Duration::from_secs(5)).expect("a read in time");
    assert!(matches!(heard(), Notice::Loaded(_)), "the read at the start");
    assert!(matches!(heard(), Notice::UsageReports(UsageReports::On)), "the second read, them alone");
    // What was confirmed is kept by a read that comes after.
    config.reload();
    assert_eq!(heard_usage_reports(&rx), UsageReports::On);
    drop(config);
    let _ = std::fs::remove_dir_all(&dir);
}

pub(super) fn paths_in(dir: &Path) -> Paths {
    Paths { yori_home: dir.into(), app_home: dir.into(), config: dir.into(), home: None }
}

const ONE: &str = "[[snippet]]\nid = \"a\"\nname = \"One\"\ncommand = \"ls\"\n";

#[test]
fn snippets_that_cant_be_read_keep_the_last_ones_and_a_missing_file_is_none() {
    let dir = scratch("snippets-read");
    let paths = paths_in(&dir);
    assert!(load(&paths, Platform::Mac, &Last::default()).snippets.is_empty());
    std::fs::write(dir.join(FILE), ONE).unwrap();
    let loaded = load(&paths, Platform::Mac, &Last::default());
    assert_eq!((loaded.snippets.len(), loaded.problems.len()), (1, 0), "{:?}", loaded.problems);
    let last = Last { snippets: loaded.snippets, ..Last::default() };
    let kept = |says: &str| {
        let loaded = load(&paths, Platform::Mac, &last);
        assert_eq!(loaded.snippets, last.snippets, "{says}");
        let [problem] = loaded.problems.as_slice() else { panic!("{:?}", loaded.problems) };
        let problem = problem.in_english();
        assert!(problem.starts_with(FILE) && problem.contains(says), "{problem}");
        // Nothing is written over it either.
        let why = snippets::change(&dir, &Change::Delete(last.snippets[0].clone())).unwrap_err().in_english();
        assert!(why.starts_with(FILE), "{why}");
    };
    std::fs::write(dir.join(FILE), "[[snippet]").unwrap();
    kept("line 1");
    std::fs::write(dir.join(FILE), "#".repeat(MAX_FILE as usize + 1)).unwrap();
    kept("isn't read");
    std::fs::remove_file(dir.join(FILE)).unwrap();
    std::os::unix::fs::symlink(dir.join("gone.toml"), dir.join(FILE)).unwrap();
    kept("a link to a file that isn't there");
    std::fs::remove_file(dir.join(FILE)).unwrap();
    assert!(load(&paths, Platform::Mac, &last).snippets.is_empty(), "deleted: none, not the last ones");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_snippets_file_is_its_owners_only_and_one_there_keeps_its_permissions() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = scratch("snippets-mode");
    let path = dir.join(FILE);
    let mode = || std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    snippets::change(&dir, &Change::Add(Text::new("One", "ls").unwrap())).unwrap();
    assert_eq!(mode(), 0o600);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    snippets::change(&dir, &Change::Add(Text::new("Two", "ls").unwrap())).unwrap();
    assert_eq!(mode(), 0o644);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_change_that_would_make_the_file_too_big_to_read_again_is_refused() {
    let dir = scratch("snippets-big");
    let nearly = format!("{ONE}#{}\n", "x".repeat(MAX_FILE as usize - ONE.len() - 10));
    std::fs::write(dir.join(FILE), &nearly).unwrap();
    let why = snippets::change(&dir, &Change::Add(Text::new("Two", "ls").unwrap())).unwrap_err().in_english();
    assert!(why.contains("1024 KiB"), "{why}");
    assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), nearly);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_thread_shows_a_change_to_the_snippets_before_it_says_how_it_went() {
    let dir = scratch("snippets-thread");
    let (tx, rx) = mpsc::channel();
    let config = Config::start(paths_in(&dir), Platform::Mac, Last::default(), move |n| drop(tx.send(n))).unwrap();
    let mut seen = Vec::new();
    let mut until_changed = || loop {
        match rx.recv_timeout(Duration::from_secs(5)).expect("a notice in time") {
            Notice::Loaded(loaded) => seen = loaded.snippets,
            Notice::SnippetsChanged(result) => return (result, seen.clone()),
            _ => panic!("only snippets were changed"),
        }
    };
    config.change_snippets(Change::Add(Text::new("One", "ls").unwrap())).unwrap();
    let (result, snippets) = until_changed();
    assert_eq!(result, Ok(()));
    let [one] = snippets.as_slice() else { panic!("{snippets:?}") };
    // Changed behind the app: refused, and what is there now shown.
    std::fs::write(dir.join(FILE), ONE.replace("ls", "pwd")).unwrap();
    config.change_snippets(Change::Delete(one.clone())).unwrap();
    let (result, snippets) = until_changed();
    assert!(result.unwrap_err().in_english().contains("changed"));
    assert_eq!(snippets[0].command, "pwd");
    drop(config);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_thread_shows_a_change_to_the_quick_actions_and_an_icon_before_it_says_how_it_went() {
    use crate::model::quick_actions::{
        Action, Builtin, Change, Definition, Does, Edited, Machines, QuickActions, icon_file::FOLDER,
    };
    let dir = scratch("actions-thread");
    let source = dir.join("deploy.svg");
    std::fs::write(&source, crate::model::icon::bundled("yori.svg").unwrap()).unwrap();
    let (tx, rx) = mpsc::channel();
    let config = Config::start(paths_in(&dir), Platform::Mac, Last::default(), move |n| drop(tx.send(n))).unwrap();
    let definition = Definition { label: "Find".into(), does: Does::Builtin(Builtin::Find), machines: Machines::Every };
    let mut to = QuickActions::default();
    to.actions.push(Action { handle: "find".into(), definition });
    let edited = Edited { from: QuickActions::default(), to, named: Vec::new() };
    config.change_quick_actions(Change::Edit(Box::new(edited))).unwrap();
    config.add_icon(source).unwrap();
    let (mut actions, mut icons, mut said) = (0, Vec::new(), Vec::new());
    while said.len() < 2 {
        match rx.recv_timeout(Duration::from_secs(5)).expect("a notice in time") {
            Notice::Loaded(loaded) => {
                actions = loaded.quick_actions.actions.len();
                icons = loaded.action_icons.into_iter().map(|i| i.file).collect();
            }
            Notice::QuickActionsChanged(result) => {
                assert_eq!((result, actions), (Ok(()), 1));
                said.push("actions");
            }
            Notice::IconAdded(result) => {
                assert_eq!(
                    (result, icons.as_slice()),
                    (Ok("deploy.svg".into()), ["deploy.svg".to_string()].as_slice())
                );
                said.push("icon");
            }
            _ => panic!("nothing else was asked"),
        }
    }
    // An icon left there by hand is found too: the folder is watched.
    std::fs::copy(dir.join(FOLDER).join("deploy.svg"), dir.join(FOLDER).join("by-hand.svg")).unwrap();
    while icons.len() < 2 {
        if let Notice::Loaded(loaded) = rx.recv_timeout(Duration::from_secs(5)).expect("a read in time") {
            icons = loaded.action_icons.into_iter().map(|i| i.file).collect();
        }
    }
    drop(config);
    let _ = std::fs::remove_dir_all(&dir);
}
