use super::*;
use crate::config::{Config, Last, Loaded, Notice, Paths, load};
use crate::language::messages::{commands, footer};
use crate::model::keymap::Platform;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// A config folder of its own, removed when the test is done with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("yori-languages-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(FOLDER)).unwrap();
        Folder(dir)
    }

    fn write(&self, file: &str, text: &str) {
        std::fs::write(self.0.join(file), text).unwrap();
    }

    fn paths(&self) -> Paths {
        let dir = || self.0.clone();
        Paths { yori_home: dir(), app_home: dir(), config: dir(), home: None }
    }

    fn load(&self, last: &Last) -> Loaded {
        load(&self.paths(), Platform::Mac, last)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn connecting(loaded: &Loaded) -> String {
    loaded.languages.show(&footer::connecting().into()).text().to_string()
}

fn in_english(problems: &[Said]) -> Vec<String> {
    problems.iter().map(Said::in_english).collect()
}

#[test]
fn a_file_alone_adds_a_language_and_what_it_leaves_out_is_english() {
    let folder = Folder::new("adds");
    folder.write("settings.toml", "language = \"fr\"\n");
    folder.write("languages/fr.toml", "name = \"Français\"\n\n[footer]\nconnecting = \"connexion…\"\n");
    let loaded = folder.load(&Last::default());
    assert_eq!(in_english(&loaded.problems), [""; 0]);
    assert_eq!((loaded.languages.name(), loaded.languages.own_file()), ("Français", true));
    assert_eq!(connecting(&loaded), "connexion…");
    assert_eq!(loaded.languages.show(&commands::connect_machine().into()).text(), "Add a machine");
}

#[test]
fn a_file_broken_while_it_is_edited_keeps_what_it_said_and_says_the_line() {
    let folder = Folder::new("broken");
    folder.write("settings.toml", "language = \"fr\"\n");
    folder.write("languages/fr.toml", "name = \"Français\"\n[footer]\nconnecting = \"connexion…\"\n");
    let last = folder.load(&Last::default()).last();
    folder.write("languages/fr.toml", "name = \"Français\"\n[footer]\nconnecting = \"conn");
    let loaded = folder.load(&last);
    assert_eq!(connecting(&loaded), "connexion…");
    assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
    assert!(loaded.problems[0].in_english().starts_with("languages/fr.toml line 3:"), "{:?}", loaded.problems);
}

#[test]
fn a_language_no_pack_has_is_said_with_its_line_and_the_app_is_in_english() {
    let folder = Folder::new("missing");
    folder.write("settings.toml", "ui_font_size = 15\nlanguage = \"fr\"\n");
    let loaded = folder.load(&Last::default());
    assert_eq!(
        in_english(&loaded.problems),
        ["settings.toml line 2: there is no language pack for `fr`: Yori is in English"]
    );
    assert_eq!(loaded.languages.chosen().to_string(), "en");
}

#[test]
fn a_file_with_many_mistakes_says_the_first_of_them_by_line_and_how_many_more() {
    let folder = Folder::new("many");
    let mistakes: String = (0..MAX_PROBLEMS + 5).map(|n| format!("nothing_{n:02} = \"x\"\n")).collect();
    folder.write("languages/fr.toml", &format!("name = \"Français\"\n[footer]\n{mistakes}"));
    folder.write("languages/not a tag.toml", "");
    folder.write("languages/ja.toml.toml", "");
    let problems = in_english(&folder.load(&Last::default()).problems);
    assert_eq!(problems.len(), MAX_PROBLEMS + 3, "{problems:?}");
    assert!(problems[0].starts_with("languages/fr.toml line 3:"), "{problems:?}");
    assert_eq!(problems[MAX_PROBLEMS], "languages/fr.toml: and 5 more");
    assert!(problems[MAX_PROBLEMS + 1].starts_with("languages/ja.toml.toml: name it"), "{problems:?}");
    assert!(problems[MAX_PROBLEMS + 2].starts_with("languages/not a tag.toml: name it"), "{problems:?}");
}

#[test]
fn a_file_added_changed_broken_repaired_and_removed_is_heard() {
    let folder = Folder::new("watch");
    folder.write("settings.toml", "language = \"fr\"\n");
    let (tell, told) = mpsc::channel();
    let config = Config::start(folder.paths(), Platform::Mac, Last::default(), move |notice| {
        let _ = tell.send(notice);
    })
    .unwrap();
    let until = |what: &str, wanted: &dyn Fn(&Loaded) -> bool| loop {
        match told.recv_timeout(Duration::from_secs(5)) {
            Ok(Notice::Loaded(loaded)) if wanted(&loaded) => return,
            Ok(_) => {}
            Err(why) => panic!("{what}: {why}"),
        }
    };
    let says = |words: &'static str| move |loaded: &Loaded| connecting(loaded) == words;
    until("no pack yet", &|loaded| loaded.problems.len() == 1);
    folder.write("languages/fr.toml", "[footer]\nconnecting = \"un\"\n");
    until("added", &says("un"));
    folder.write("languages/fr.toml", "[footer]\nconnecting = \"deux\"\n");
    until("changed", &says("deux"));
    folder.write("languages/fr.toml", "[footer");
    until("broken", &|loaded| loaded.problems.len() == 1 && connecting(loaded) == "deux");
    folder.write("languages/fr.toml", "[footer]\nconnecting = \"trois\"\n");
    until("repaired", &says("trois"));
    std::fs::remove_file(folder.0.join("languages/fr.toml")).unwrap();
    until("removed", &says("connecting to the daemon…"));
    drop(config);
}

/// A problem may be all the footer says, so a name out of a file is cut and
/// can't turn the text around it.
#[test]
fn a_problem_is_never_longer_than_a_line_or_two_and_hides_nothing() {
    let folder = Folder::new("hostile");
    let name = "x".repeat(900_000);
    folder.write("languages/fr.toml", &format!("[footer]\n\"{name}\" = \"x\"\n\"a\\u202Eb\" = \"x\"\n"));
    let problems = in_english(&folder.load(&Last::default()).problems);
    assert_eq!(problems.len(), 2, "{} problems", problems.len());
    let around = "languages/fr.toml line 2: `` isn't a text of Yori's";
    let longest = around.len() + 201;
    assert!(problems.iter().all(|p| p.chars().count() <= longest && !p.contains('\u{202E}')));
}

#[test]
fn a_link_to_nothing_is_said_and_its_old_words_go() {
    let folder = Folder::new("link");
    folder.write("settings.toml", "language = \"fr\"\n");
    folder.write("mine.toml", "[footer]\nconnecting = \"connexion…\"\n");
    std::os::unix::fs::symlink(folder.0.join("mine.toml"), folder.0.join("languages/fr.toml")).unwrap();
    let first = folder.load(&Last::default());
    assert_eq!(connecting(&first), "connexion…");
    std::fs::remove_file(folder.0.join("mine.toml")).unwrap();
    let loaded = folder.load(&first.last());
    assert_eq!(loaded.problems.len(), 2, "the link, and the language now missing: {:?}", loaded.problems);
    assert_eq!(connecting(&loaded), "connecting to the daemon…");
}

/// The thread that reads also writes settings, so a file as large as is read
/// and all of it mistakes must not hold it.
#[test]
fn the_largest_file_is_read_in_good_time() {
    let folder = Folder::new("large");
    let mut text = String::from("name = \"Français\"\n[footer]\n");
    let mut n = 0;
    while text.len() < 1024 * 1024 - 64 {
        text.push_str(&format!("k{n} = \"{{\"\n"));
        n += 1;
    }
    folder.write("languages/fr.toml", &text);
    let started = Instant::now();
    let loaded = folder.load(&Last::default());
    let took = started.elapsed();
    println!("read {n} mistaken texts in {took:?}");
    assert_eq!(loaded.problems.len(), MAX_PROBLEMS + 1);
    assert!(took < Duration::from_secs(5), "{took:?}");
}

fn japanese() -> Tag {
    Tag::parse("ja").unwrap()
}

#[test]
fn a_file_to_edit_is_made_where_there_is_none_or_nothing_is_in_it() {
    let folder = Folder::new("made");
    for empty in [false, true] {
        if empty {
            folder.write("languages/ja.toml", "");
        }
        let path = file_to_edit(&folder.0, &japanese()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), language::file_to_edit(&japanese()));
        let loaded = folder.load(&Last::default());
        assert_eq!(in_english(&loaded.problems), [""; 0]);
        assert_eq!(std::fs::read_dir(folder.0.join(FOLDER)).unwrap().count(), 1, "nothing left beside it");
    }
}

#[test]
fn a_file_with_anything_in_it_is_never_written_to() {
    let folder = Folder::new("kept");
    let over = "#".repeat(super::super::MAX_FILE as usize + 1);
    for text in ["\n", "not toml", &over] {
        folder.write("languages/ja.toml", text);
        let path = file_to_edit(&folder.0, &japanese()).unwrap();
        assert!(std::fs::read_to_string(path).unwrap() == text, "{} bytes kept", text.len());
    }
    // One that comes between the look and the write is kept too.
    let path = folder.0.join("languages/fr.toml");
    std::fs::write(&path, "name = \"Français\"\n").unwrap();
    write_where_nothing_is(&path, b"made").unwrap();
    assert_eq!(std::fs::read_to_string(path).unwrap(), "name = \"Français\"\n");
    assert_eq!(std::fs::read_dir(folder.0.join(FOLDER)).unwrap().count(), 2, "nothing left beside them");
}

#[cfg(unix)]
#[test]
fn what_isnt_a_file_to_write_is_refused_and_left() {
    let folder = Folder::new("refused");
    let path = folder.0.join("languages/ja.toml");
    let why = |says: &str| {
        let why = file_to_edit(&folder.0, &japanese()).unwrap_err().in_english();
        assert!(why.starts_with("languages/ja.toml: ") && why.contains(says), "{why}");
    };
    std::fs::create_dir(&path).unwrap();
    why("isn't a regular file");
    std::fs::remove_dir(&path).unwrap();
    std::os::unix::fs::symlink(folder.0.join("gone.toml"), &path).unwrap();
    why("a link to a file that isn't there");
    std::fs::remove_file(&path).unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    let may = |mode| std::fs::set_permissions(folder.0.join(FOLDER), std::fs::Permissions::from_mode(mode)).unwrap();
    may(0o500);
    let refused = file_to_edit(&folder.0, &japanese());
    may(0o700);
    assert!(refused.unwrap_err().in_english().contains("languages/ja.toml"));
    assert!(!path.exists());
}

#[test]
fn the_thread_reads_the_file_it_made_before_it_says_where() {
    let folder = Folder::new("asked");
    let (tx, rx) = mpsc::channel();
    let config = Config::start(folder.paths(), Platform::Mac, Last::default(), move |n| drop(tx.send(n))).unwrap();
    config.language_file(Tag::parse("fr").unwrap()).unwrap();
    let mut listed = false;
    loop {
        match rx.recv_timeout(Duration::from_secs(5)).expect("an answer in time") {
            Notice::Loaded(loaded) => listed = loaded.language_files.iter().any(|file| file.path.ends_with("fr.toml")),
            Notice::LanguageFile(file) => break assert_eq!(file, Ok(folder.0.join("languages/fr.toml"))),
            _ => panic!("nothing else was asked"),
        }
    }
    assert!(listed, "read first");
}
