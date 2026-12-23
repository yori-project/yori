use super::*;
use crate::config::{Config, Last, Loaded, Notice, Paths, load};
use crate::language::messages::footer;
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

#[test]
fn a_file_alone_adds_a_language_and_what_it_leaves_out_is_english() {
    let folder = Folder::new("adds");
    folder.write("settings.toml", "language = \"fr\"\n");
    folder.write("languages/fr.toml", "name = \"Français\"\n\n[footer]\nconnecting = \"connexion…\"\n");
    let loaded = folder.load(&Last::default());
    assert_eq!(loaded.problems, [""; 0]);
    assert_eq!((loaded.languages.name(), loaded.languages.own_file()), ("Français", true));
    assert_eq!(connecting(&loaded), "connexion…");
    assert_eq!(loaded.languages.show(&footer::add_machine().into()).text(), "Add a machine");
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
    assert!(loaded.problems[0].starts_with("languages/fr.toml line 3:"), "{:?}", loaded.problems);
}

#[test]
fn a_language_no_pack_has_is_said_with_its_line_and_the_app_is_in_english() {
    let folder = Folder::new("missing");
    folder.write("settings.toml", "ui_font_size = 15\nlanguage = \"fr\"\n");
    let loaded = folder.load(&Last::default());
    assert_eq!(loaded.problems, ["settings.toml line 2: there is no language pack for `fr`: Yori is in English"]);
    assert_eq!(loaded.languages.chosen().to_string(), "en");
}

#[test]
fn a_file_with_many_mistakes_says_the_first_of_them_by_line_and_how_many_more() {
    let folder = Folder::new("many");
    let mistakes: String = (0..MAX_PROBLEMS + 5).map(|n| format!("nothing_{n:02} = \"x\"\n")).collect();
    folder.write("languages/fr.toml", &format!("name = \"Français\"\n[footer]\n{mistakes}"));
    folder.write("languages/not a tag.toml", "");
    let problems = folder.load(&Last::default()).problems;
    assert_eq!(problems.len(), MAX_PROBLEMS + 2, "{problems:?}");
    assert!(problems[0].starts_with("languages/fr.toml line 3:"), "{problems:?}");
    assert_eq!(problems[MAX_PROBLEMS], "languages/fr.toml: and 5 more");
    assert!(problems[MAX_PROBLEMS + 1].starts_with("languages/not a tag.toml: name it"), "{problems:?}");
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
