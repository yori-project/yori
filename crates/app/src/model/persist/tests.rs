//! What the saved state's files keep.

use super::*;
use std::path::PathBuf;

/// A layout as 0.1.1 wrote it, every part of it set: a window, the
/// strip's groups, the tab shown and its focus, files, a solo session's
/// own tabs and the list of windows.
const AS_0_1_1_WROTE_IT: &str = include_str!("../../../golden/0.1.1/layout.json");

pub(super) fn sample() -> Saved {
    serde_json::from_str(AS_0_1_1_WROTE_IT).unwrap()
}

/// A folder of this test's own, gone with it.
pub(super) struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("yori-app-persist-{name}-{}", std::process::id()));
        // One a run that was killed left.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    pub fn text(&self, file: &str) -> String {
        std::fs::read_to_string(self.0.join(file)).unwrap()
    }

    pub fn write(&self, file: &str, text: &str) {
        std::fs::write(self.0.join(file), text).unwrap();
    }

    pub fn has(&self, file: &str) -> bool {
        self.0.join(file).exists()
    }

    /// What a launch now goes by.
    pub fn read(&self) -> Option<Saved> {
        Store::open(&self.0).saved
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A save that went as it should, nothing replaced.
pub(super) const SAVED: Saving = Saving::Written { replaced: Vec::new(), copy_behind: None };

#[test]
fn a_layout_round_trips_through_the_files() {
    let folder = Folder::new("round-trip");
    assert_eq!(Store::open(&folder.0).store.save(sample()).unwrap(), SAVED);
    assert_eq!(folder.read(), Some(sample()));
    for file in [STATE_FILE, COPY_FILE] {
        let text = folder.text(file);
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(value.get("tabs").is_none(), "no part 1 tabs in this format: {text}");
        assert_eq!(value["layouts"][0]["tabs"][0]["root"]["split"]["axis"], "down", "a solo session's own: {text}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(folder.0.join(file)).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }
}

#[test]
fn the_agents_views_choices_round_trip_and_a_file_without_them_reads_the_defaults() {
    use super::super::agents_view::Order;
    let folder = Folder::new("agents");
    let choices = |saved: Option<Saved>| {
        let window = saved.expect("it reads").window;
        (window.agents_order(), window.agents_mine_only)
    };
    folder.write(COPY_FILE, &serde_json::to_string(&sample()).unwrap());
    assert_eq!(choices(folder.read()), (Order::Machine, true));
    // The defaults aren't written; an older file (or one with a word
    // this build doesn't know) reads as by urgency, every agent.
    let mut plain = sample();
    plain.window.agents_order = None;
    plain.window.agents_mine_only = false;
    let text = serde_json::to_string(&plain).unwrap();
    assert!(!text.contains("agents_order") && !text.contains("agents_mine_only"), "{text}");
    folder.write(COPY_FILE, &text);
    assert_eq!(choices(folder.read()), (Order::Urgency, false));
    let odd = text.replacen("\"sidebar_visible\":true", "\"sidebar_visible\":true,\"agents_order\":\"sideways\"", 1);
    assert_ne!(odd, text);
    folder.write(COPY_FILE, &odd);
    assert_eq!(choices(folder.read()), (Order::Urgency, false));
}

#[test]
fn a_part_1_layout_is_read_with_its_tabs_to_move() {
    let folder = Folder::new("part1");
    let part1 = serde_json::json!({
        "version": 1,
        "window": {"width": 1200.0, "height": 800.0, "sidebar_width": 260.0, "sidebar_visible": true},
        "tabs": [{"root": {"split": {"axis": "right", "ratio": 0.4,
            "first": {"pane": {"terminal": "api"}}, "second": {"pane": {"terminal": null}}}}, "focus": 1}],
        "active": 0,
    });
    folder.write(COPY_FILE, &part1.to_string());
    let saved = folder.read().expect("it reads");
    assert_eq!(saved.version, PART_1);
    assert_eq!(saved.tabs.len(), 1);
    assert!(saved.groups.is_empty() && saved.selected.is_none());
}

#[test]
fn a_file_this_version_cant_read_is_kept_and_never_written_over() {
    let folder = Folder::new("kept");
    let other = |file| if file == STATE_FILE { COPY_FILE } else { STATE_FILE };
    for file in [STATE_FILE, COPY_FILE] {
        for (text, says) in [
            ("{\"version\": 99, \"tabs\": []}", "newer Yori (version 99)"),
            ("not json", "a file Yori can read"),
            ("{\"tabs\": 1}", "its version is missing or unknown"),
        ] {
            folder.write(file, text);
            let Opened { mut store, saved, said } = Store::open(&folder.0);
            assert_eq!(saved, None);
            let why = said.first().expect("a problem").in_english();
            assert!(why.contains(says) && why.contains("left as it is") && why.contains(file), "{why}");
            assert_eq!(store.save(sample()).unwrap(), Saving::LeftAlone, "saved over it");
            let saver = Saver::start(store, |_| ()).unwrap();
            saver.save(sample());
            drop(saver);
            assert_eq!(folder.text(file), text, "written over");
            assert!(!folder.has(other(file)), "nor is the other written");
        }
        std::fs::remove_file(folder.0.join(file)).unwrap();
    }
    let Opened { store, saved, said } = Store::open(&folder.0);
    assert_eq!((saved, said), (None, Vec::new()));
    let saver = Saver::start(store, |_| ()).unwrap();
    saver.save(sample());
    drop(saver);
    assert_eq!(folder.read(), Some(sample()));
}

/// What this release writes of [`sample`]'s model, the changes view's
/// layout left at its default.
fn as_this_release_writes() -> Saved {
    let mut saved = sample();
    saved.window.diff_layout = None;
    saved
}

/// [`as_this_release_writes`] as a later release wrote it: keys this
/// release doesn't know at every depth, a word it can't read, a tab of a
/// kind it doesn't know and one whose id it can't read. The first is in
/// the window, after the tab it follows there, shown and with focus.
fn as_a_later_release_wrote_it() -> serde_json::Value {
    let mut later = serde_json::to_value(as_this_release_writes()).unwrap();
    let mut add = |at: &str, key: &str, value: serde_json::Value| {
        later.pointer_mut(at).unwrap().as_object_mut().unwrap().insert(key.into(), value);
    };
    add("", "themes", serde_json::json!({"w1": "dusk"}));
    add("/window", "zoom", serde_json::json!(1.25));
    add("/window", "diff_layout", serde_json::json!("inline"));
    add("/groups/0", "pinned", serde_json::json!(true));
    add("/selected", "since", serde_json::json!(3));
    add("/focus/0", "cursor", serde_json::json!([1, 2]));
    add("/files", "sort", serde_json::json!("recent"));
    add("/files/viewers/0", "line", serde_json::json!(40));
    add("/layouts/0", "colour", serde_json::json!("lime"));
    add("/layouts/0/tabs/0", "title", serde_json::json!("build"));
    add("/layouts/0/tabs/0/root/split", "gap", serde_json::json!(0.1));
    add("/layouts/0/tabs/0/root/split/first/pane", "zoomed", serde_json::json!(true));
    add("/windows/0", "monitor", serde_json::json!("left"));
    add("/windows/0/tabs/0", "pinned", serde_json::json!(true));
    let tabs = later.pointer_mut("/layouts/0/tabs").unwrap().as_array_mut().unwrap();
    tabs.insert(0, serde_json::json!({"id": "#00000000000000b3", "root": {"canvas": {"id": "#00000000000000c5"}}}));
    tabs.push(serde_json::json!({"id": "b4", "root": {"pane": {"id": "#00000000000000c6", "terminal": "x"}}}));
    let kept = serde_json::json!({"machine": "4f2c91d077aba91e", "session": "#00000000000000a1", "tab": KEPT_TAB});
    later["selected"]["tab"] = serde_json::json!(KEPT_TAB);
    later["windows"][0]["tabs"].as_array_mut().unwrap().push(kept.clone());
    later["windows"][0]["selected"] = kept;
    let focus = serde_json::json!({
        "machine": "4f2c91d077aba91e", "session": "#00000000000000a1", "tab": KEPT_TAB, "pane": "#00000000000000c5",
    });
    later["focus"].as_array_mut().unwrap().push(focus);
    later
}

/// The tab of a kind this release doesn't know in
/// [`as_a_later_release_wrote_it`].
const KEPT_TAB: &str = "#00000000000000b3";

/// What this release writes of [`as_a_later_release_wrote_it`] read, the
/// person having picked no other tab: as of [`sample`]'s model, with no
/// tab shown (the kept one stays shown).
fn as_this_release_writes_it_back() -> Saved {
    let mut saved = as_this_release_writes();
    saved.selected = None;
    saved.windows[0].selected = None;
    saved
}

#[test]
fn what_a_later_release_wrote_that_this_one_doesnt_understand_is_written_back_as_it_was() {
    let folder = Folder::new("later");
    folder.write(COPY_FILE, &as_a_later_release_wrote_it().to_string());
    let Opened { mut store, saved: read, .. } = Store::open(&folder.0);
    let read = read.expect("a later release's layout of this format reads");
    // Read as this release can: the word as its default, two tabs unshown.
    assert_eq!(read.window.diff_layout(), super::super::changes::DiffLayout::Unified);
    let shown = read.layouts[0].tabs.iter().filter_map(OrUnknown::known);
    assert_eq!(shown.map(|t| t.id.as_str()).collect::<Vec<_>>(), ["#00000000000000b2"]);
    assert_eq!(read.windows[0].selected.as_ref().map(|t| t.tab.as_str()), Some(KEPT_TAB));
    assert_eq!(store.save(as_this_release_writes_it_back()).unwrap(), SAVED);
    for file in [STATE_FILE, COPY_FILE] {
        let mut written: serde_json::Value = serde_json::from_str(&folder.text(file)).unwrap();
        let keys = written.as_object_mut().unwrap();
        assert!(keys.remove("save").is_some());
        assert_eq!(keys.remove("copies").is_some(), file == STATE_FILE);
        assert_eq!(written, as_a_later_release_wrote_it(), "{file}");
    }
}

#[test]
fn a_layout_needing_a_feature_this_release_lacks_is_left_alone_and_says_which() {
    let folder = Folder::new("required");
    let mut later = as_a_later_release_wrote_it();
    later["required"] = serde_json::json!(["canvas-tabs", "tab-colours"]);
    let text = later.to_string();
    folder.write(COPY_FILE, &text);
    let Opened { mut store, saved, said } = Store::open(&folder.0);
    assert_eq!(saved, None);
    let want = format!(
        "{} is from a newer Yori (canvas-tabs, tab-colours), so it's left as it is and changes aren't saved",
        folder.0.join(COPY_FILE).display()
    );
    assert_eq!(said.iter().map(|s| s.in_english()).collect::<Vec<_>>(), [want]);
    assert_eq!(store.save(as_this_release_writes()).unwrap(), Saving::LeftAlone);
    assert_eq!(folder.text(COPY_FILE), text, "written over");
    // Needing none, it reads.
    later["required"] = serde_json::json!([]);
    folder.write(COPY_FILE, &later.to_string());
    assert!(folder.read().is_some());
}

#[test]
fn a_close_not_done_yet_is_in_the_state_and_an_older_version_sees_nothing_of_it() {
    let folder = Folder::new("closing");
    let close = serde_json::json!([{
        "machine": "m", "session": "s", "terminal": "#1", "panes": ["#2"], "window": "w1", "later": true,
    }]);
    let mut asked = sample();
    asked.closing = serde_json::from_value(close).unwrap();
    Store::open(&folder.0).store.save(asked.clone()).unwrap();
    assert_eq!(folder.read(), Some(asked.clone()));
    assert!(!folder.text(COPY_FILE).contains("closing"));
    // One an older version writes is taken without it: the pane was there.
    let theirs = folder.text(COPY_FILE).replacen("\"sidebar_visible\": true", "\"sidebar_visible\": false", 1);
    assert_ne!(theirs, folder.text(COPY_FILE));
    folder.write(COPY_FILE, &theirs);
    assert_eq!(folder.read().unwrap().closing, []);
    // On a copy that was behind too.
    let stale: serde_json::Value = serde_json::from_str(&theirs).unwrap();
    folder.write(COPY_FILE, &theirs.replace(stale["save"].as_str().unwrap(), "0123456789abcdef"));
    assert_eq!(folder.read().unwrap().closing, []);
}
