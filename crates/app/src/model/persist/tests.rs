//! `layout.json`'s tests.

use super::*;

/// A layout as 0.1.1 wrote it, every part of it set: a window, the
/// strip's groups, the tab shown and its focus, files, a solo session's
/// own tabs and the list of windows.
const AS_0_1_1_WROTE_IT: &str = include_str!("../../../golden/0.1.1/layout.json");

fn sample() -> Saved {
    serde_json::from_str(AS_0_1_1_WROTE_IT).unwrap()
}

#[test]
fn a_layout_round_trips_through_the_file() {
    let dir = std::env::temp_dir().join(format!("yori-app-persist-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.json");
    write(&path, &sample()).unwrap();
    assert_eq!(load(&path), Loaded::Saved(sample()));
    let text = std::fs::read_to_string(&path).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(value.get("tabs").is_none(), "no part 1 tabs in this format: {text}");
    assert_eq!(value["layouts"][0]["tabs"][0]["root"]["split"]["axis"], "down", "a solo session's own: {text}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_agents_views_choices_round_trip_and_a_file_without_them_reads_the_defaults() {
    use super::super::agents_view::Order;
    let dir = std::env::temp_dir().join(format!("yori-app-persist-agents-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.json");
    write(&path, &sample()).unwrap();
    let Loaded::Saved(saved) = load(&path) else { panic!("{:?}", load(&path)) };
    assert_eq!((saved.window.agents_order(), saved.window.agents_mine_only), (Order::Machine, true));
    // The defaults aren't written; an older file (or one with a word
    // this build doesn't know) reads as by urgency, every agent.
    let mut plain = sample();
    plain.window.agents_order = None;
    plain.window.agents_mine_only = false;
    write(&path, &plain).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("agents_order") && !text.contains("agents_mine_only"), "{text}");
    let Loaded::Saved(saved) = load(&path) else { panic!("{:?}", load(&path)) };
    assert_eq!((saved.window.agents_order(), saved.window.agents_mine_only), (Order::Urgency, false));
    let odd =
        text.replacen("\"sidebar_visible\": true", "\"sidebar_visible\": true, \"agents_order\": \"sideways\"", 1);
    assert_ne!(odd, text);
    std::fs::write(&path, odd).unwrap();
    let Loaded::Saved(saved) = load(&path) else { panic!("{:?}", load(&path)) };
    assert_eq!(saved.window.agents_order(), Order::Urgency);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_part_1_layout_is_read_with_its_tabs_to_move() {
    let dir = std::env::temp_dir().join(format!("yori-app-persist-part1-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.json");
    let part1 = serde_json::json!({
        "version": 1,
        "window": {"width": 1200.0, "height": 800.0, "sidebar_width": 260.0, "sidebar_visible": true},
        "tabs": [{"root": {"split": {"axis": "right", "ratio": 0.4,
            "first": {"pane": {"terminal": "api"}}, "second": {"pane": {"terminal": null}}}}, "focus": 1}],
        "active": 0,
    });
    std::fs::write(&path, part1.to_string()).unwrap();
    let Loaded::Saved(saved) = load(&path) else { panic!("{:?}", load(&path)) };
    assert_eq!(saved.version, PART_1);
    assert_eq!(saved.tabs.len(), 1);
    assert!(saved.groups.is_empty() && saved.selected.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_layout_this_version_cant_read_is_kept_and_never_written_over() {
    let dir = std::env::temp_dir().join(format!("yori-app-persist-kept-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.json");
    for (text, says) in [
        ("{\"version\": 99, \"tabs\": []}", "newer Yori (format 99"),
        ("not json", "can read"),
        ("{\"tabs\": 1}", "doesn't read"),
    ] {
        std::fs::write(&path, text).unwrap();
        let (mut store, saved) = Store::open(&path);
        assert_eq!(saved, None);
        let why = store.problem().expect("a problem").to_string();
        assert!(why.contains(says) && why.contains("left as it is"), "{why}");
        assert_eq!(store.save(sample()).unwrap(), Saving::LeftAlone, "saved over it");
        drop(Saver::start(store.clone()).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "written over");
    }
    std::fs::remove_file(&path).unwrap();
    let (store, saved) = Store::open(&path);
    assert_eq!((saved, store.problem()), (None, None));
    let saver = Saver::start(store).unwrap();
    saver.save(sample());
    drop(saver);
    assert_eq!(load(&path), Loaded::Saved(sample()));
    std::fs::remove_dir_all(&dir).unwrap();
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
    let dir = std::env::temp_dir().join(format!("yori-app-persist-later-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.json");
    std::fs::write(&path, as_a_later_release_wrote_it().to_string()).unwrap();
    let (mut store, read) = Store::open(&path);
    let read = read.expect("a later release's layout of this format reads");
    // Read as this release can: the word as its default, two tabs unshown.
    assert_eq!(read.window.diff_layout(), super::super::changes::DiffLayout::Unified);
    let shown = read.layouts[0].tabs.iter().filter_map(OrUnknown::known);
    assert_eq!(shown.map(|t| t.id.as_str()).collect::<Vec<_>>(), ["#00000000000000b2"]);
    assert_eq!(read.windows[0].selected.as_ref().map(|t| t.tab.as_str()), Some(KEPT_TAB));
    assert_eq!(store.save(as_this_release_writes_it_back()).unwrap(), Saving::Written { replaced: Vec::new() });
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written, as_a_later_release_wrote_it());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_layout_needing_a_feature_this_release_lacks_is_left_alone_and_says_which() {
    let dir = std::env::temp_dir().join(format!("yori-app-persist-required-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.json");
    let mut later = as_a_later_release_wrote_it();
    later["required"] = serde_json::json!(["canvas-tabs", "tab-colours"]);
    let text = later.to_string();
    std::fs::write(&path, &text).unwrap();
    let (mut store, read) = Store::open(&path);
    assert_eq!(read, None);
    let why = store.problem().expect("a problem").to_string();
    let said = format!(
        "{} is from a newer Yori and needs features this one lacks (canvas-tabs, tab-colours): it's left as it \
         is, and this window's layout isn't saved over it",
        path.display()
    );
    assert_eq!(why, said);
    assert_eq!(store.save(as_this_release_writes()).unwrap(), Saving::LeftAlone);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "written over");
    // Needing none, it reads.
    later["required"] = serde_json::json!([]);
    std::fs::write(&path, later.to_string()).unwrap();
    assert!(Store::open(&path).1.is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}
