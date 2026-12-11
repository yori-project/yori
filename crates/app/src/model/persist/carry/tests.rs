//! What a write of `layout.json` carries forward of the layout last read
//! or written.

use super::*;
use crate::model::changes::DiffLayout;
use serde_json::{Value, json};

/// A layout of `layouts` (as JSON), the rest of it the least there is.
fn layout_of(layouts: Value) -> Saved {
    serde_json::from_value(json!({
        "version": 3,
        "window": {"width": 1200.0, "height": 800.0, "sidebar_width": 260.0, "sidebar_visible": true},
        "layouts": layouts,
    }))
    .unwrap()
}

/// Session `api`'s own tabs, by id: `kept:` before one makes it a later
/// release's that this one can't show.
fn api(tabs: &[&str]) -> Value {
    let tabs: Vec<Value> = tabs
        .iter()
        .map(|tab| match tab.strip_prefix("kept:") {
            Some(id) => json!({"id": id, "root": {"canvas": {"id": "#00000000000000c1"}}}),
            None => json!({"id": tab, "root": {"pane": {"id": "#00000000000000c2", "terminal": "t"}}}),
        })
        .collect();
    json!([{"machine": "4f2c91d077aba91e", "session": "api", "tabs": tabs}])
}

/// The ids of session `api`'s tabs as `saved` has them, `kept:` before one
/// kept without being understood.
fn tabs(saved: &Saved) -> Vec<String> {
    saved.layouts[0]
        .tabs
        .iter()
        .map(|tab| match tab {
            OrUnknown::Known(tab) => tab.id.clone(),
            OrUnknown::Unknown(value) => format!("kept:{}", value["id"].as_str().unwrap()),
        })
        .collect()
}

#[test]
fn a_kept_tab_stays_after_the_tab_it_followed_or_the_nearest_earlier_one_still_there() {
    let last = layout_of(api(&["a", "kept:x", "b", "kept:y", "kept:z"]));
    let (moved, notes) = carried(layout_of(api(&["b", "a"])), &last);
    assert_eq!(tabs(&moved), ["b", "kept:y", "kept:z", "a", "kept:x"]);
    assert!(notes.is_empty(), "{notes:?}");
    // `a` closed here: `x` followed nothing still there, so it goes first.
    let (closed, _) = carried(layout_of(api(&["b", "c"])), &last);
    assert_eq!(tabs(&closed), ["kept:x", "b", "kept:y", "kept:z", "c"]);
}

#[test]
fn a_tab_this_release_writes_at_a_kept_tabs_id_replaces_it_and_says_so() {
    let last = layout_of(api(&["a", "kept:x"]));
    let (written, notes) = carried(layout_of(api(&["a", "x"])), &last);
    assert_eq!(tabs(&written), ["a", "x"]);
    assert_eq!(
        notes,
        ["the tab x of session api on 4f2c91d077aba91e, as a later Yori kept it, was replaced by this one's"]
    );
}

#[test]
fn a_layout_written_with_no_tab_of_its_own_keeps_its_kept_tabs_and_one_not_written_goes_with_them() {
    let mut last = layout_of(api(&["a", "kept:x"]));
    last.layouts[0].known = vec!["t".into()];
    let mut none_here = layout_of(api(&[]));
    none_here.layouts[0].known = vec!["t".into()];
    let (written, _) = carried(none_here, &last);
    assert_eq!(tabs(&written), ["kept:x"]);
    assert_eq!(written.layouts[0].known, ["t"]);
    // Not written (its session ended, or its machine was forgotten): it
    // goes, the tab it kept with it.
    let (gone, _) = carried(layout_of(json!([])), &last);
    assert!(gone.layouts.is_empty());
    // Written with no tab at all, it goes too.
    let (empty, _) = carried(layout_of(api(&[])), &layout_of(api(&["a"])));
    assert!(empty.layouts.is_empty());
}

/// [`layout_of`] `api(&["a", "kept:x", "b"])`, its window holding `refs`
/// (tab ids) and showing `shown`, with the focus of `focus`'s tabs.
fn windowed(refs: &[&str], shown: Option<&str>, focus: &[&str]) -> Saved {
    let tab_ref = |tab: &str| json!({"machine": "4f2c91d077aba91e", "session": "api", "tab": tab});
    let mut saved = layout_of(api(&["a", "kept:x", "b"]));
    let window = json!({
        "id": "w1", "width": 1200.0, "height": 800.0, "sidebar_width": 260.0, "sidebar_visible": true,
        "tabs": refs.iter().map(|t| tab_ref(t)).collect::<Vec<_>>(),
        "selected": shown.map(tab_ref),
    });
    saved.windows = vec![serde_json::from_value(window).unwrap()];
    saved.selected = shown.map(|t| serde_json::from_value(tab_ref(t)).unwrap());
    saved.focus = focus
        .iter()
        .map(|t| {
            let f = json!({"machine": "4f2c91d077aba91e", "session": "api", "tab": t, "pane": "#00000000000000c2"});
            serde_json::from_value(f).unwrap()
        })
        .collect();
    saved
}

#[test]
fn a_windows_references_to_a_kept_tab_and_its_focus_stay_in_their_place() {
    let last = windowed(&["a", "x", "b"], Some("a"), &["a", "x", "b"]);
    let mut new = windowed(&["b", "a"], Some("a"), &["b", "a"]);
    new.layouts = layout_of(api(&["a", "b"])).layouts;
    let (written, notes) = carried(new, &last);
    let refs: Vec<&str> = written.windows[0].tabs.iter().map(|t| t.tab.as_str()).collect();
    assert_eq!(refs, ["b", "a", "x"], "after the one it followed");
    let focus: Vec<&str> = written.focus.iter().map(|f| f.tab.as_str()).collect();
    assert_eq!(focus, ["b", "a", "x"]);
    assert!(notes.is_empty(), "{notes:?}");
    // Its session's layout gone, they go with it.
    let mut forgotten = windowed(&["b"], Some("b"), &["b"]);
    forgotten.layouts.clear();
    let (written, _) = carried(forgotten, &last);
    assert_eq!(written.windows[0].tabs.iter().map(|t| t.tab.as_str()).collect::<Vec<_>>(), ["b"]);
    assert_eq!(written.focus.iter().map(|f| f.tab.as_str()).collect::<Vec<_>>(), ["b"]);
}

#[test]
fn a_kept_tab_shown_stays_until_one_is_picked_here_which_replaces_it_and_says_so() {
    let last = windowed(&["a", "x"], Some("x"), &[]);
    // As this release writes it: none of the kept tab.
    let mine = |shown| {
        let mut new = windowed(&["a"], shown, &[]);
        new.layouts = layout_of(api(&["a", "b"])).layouts;
        new
    };
    let (kept, notes) = carried(mine(None), &last);
    assert_eq!(kept.windows[0].selected.as_ref().map(|t| t.tab.as_str()), Some("x"));
    assert_eq!(kept.selected.as_ref().map(|t| t.tab.as_str()), Some("x"));
    assert!(notes.is_empty(), "{notes:?}");
    let (picked, notes) = carried(mine(Some("a")), &last);
    assert_eq!(picked.windows[0].selected.as_ref().map(|t| t.tab.as_str()), Some("a"));
    assert_eq!(picked.selected.as_ref().map(|t| t.tab.as_str()), Some("a"));
    assert_eq!(
        notes,
        [
            "the tab shown, the tab x of session api on 4f2c91d077aba91e as a later Yori kept it, was replaced by the \
             one picked here",
            "the tab window w1 shows, the tab x of session api on 4f2c91d077aba91e as a later Yori kept it, was \
             replaced by the one picked here",
        ]
    );
}

#[test]
fn a_word_this_release_cant_read_stays_until_one_is_chosen_here() {
    let mut last = layout_of(json!([]));
    last.window = serde_json::from_value(json!({
        "width": 1200.0, "height": 800.0, "sidebar_width": 260.0, "sidebar_visible": true,
        "diff_layout": "inline", "agents_order": "machine",
    }))
    .unwrap();
    assert_eq!(last.window.diff_layout(), DiffLayout::default(), "read as the default");
    let (kept, notes) = carried(layout_of(json!([])), &last);
    assert_eq!(serde_json::to_value(&kept.window).unwrap()["diff_layout"], "inline");
    assert!(notes.is_empty(), "{notes:?}");
    let mut chosen = layout_of(json!([]));
    chosen.window.diff_layout = Some(OrUnknown::Known(DiffLayout::SideBySide));
    let (written, notes) = carried(chosen, &last);
    assert_eq!(serde_json::to_value(&written.window).unwrap()["diff_layout"], "side-by-side");
    assert_eq!(
        notes,
        ["the changes view's layout, \"inline\" as a later Yori chose it, was replaced by the one chosen here"]
    );
    // A word this release knows, set back to the default here, goes.
    let (unset, _) = carried(layout_of(json!([])), &last);
    assert!(serde_json::to_value(&unset.window).unwrap().get("agents_order").is_none());
}

#[test]
fn keys_go_back_on_the_item_at_the_same_key_and_go_with_an_item_removed() {
    let last: Saved = serde_json::from_value(json!({
        "version": 3,
        "window": {"width": 1200.0, "height": 800.0, "sidebar_width": 260.0, "sidebar_visible": true},
        "groups": [
            {"machine": "m", "session": "api", "pinned": true},
            {"machine": "m", "session": "docs", "colour": "teal"},
        ],
        "layouts": [{"machine": "m", "session": "api", "colour": "lime", "tabs": [
            {"id": "a", "title": "build", "root": {"split": {
                "id": "s", "axis": "down", "ratio": 0.5, "gap": 0.1,
                "first": {"pane": {"id": "p", "terminal": "t", "zoomed": true}},
                "second": {"pane": {"id": "q", "terminal": "u"}},
            }}},
        ]}],
    }))
    .unwrap();
    let mine: Saved = serde_json::from_value(json!({
        "version": 3,
        "window": {"width": 1200.0, "height": 800.0, "sidebar_width": 260.0, "sidebar_visible": true},
        "groups": [{"machine": "m", "session": "api"}],
        "layouts": [{"machine": "m", "session": "api", "tabs": [
            {"id": "a", "root": {"split": {
                "id": "s", "axis": "right", "ratio": 0.5,
                "first": {"pane": {"id": "q", "terminal": "u"}},
                "second": {"pane": {"id": "r", "terminal": "v"}},
            }}},
        ]}],
    }))
    .unwrap();
    let (written, _) = carried(mine, &last);
    let written = serde_json::to_value(&written).unwrap();
    assert_eq!(written["groups"], json!([{"machine": "m", "session": "api", "pinned": true}]), "docs went");
    let layout = &written["layouts"][0];
    assert_eq!((&layout["colour"], &layout["tabs"][0]["title"]), (&json!("lime"), &json!("build")));
    let split = &layout["tabs"][0]["root"]["split"];
    assert_eq!((&split["axis"], &split["gap"]), (&json!("right"), &json!(0.1)), "its own axis, the kept gap");
    assert!(split["first"]["pane"].get("zoomed").is_none(), "p went with its keys");
    assert_eq!(split["second"]["pane"], json!({"id": "r", "terminal": "v"}), "r is new");
}
