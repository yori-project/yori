//! Every cell of the merge's table (`docs/designs/layout-state.md`).

use super::super::made::{Window, are, state, tabs, windows, with};
use super::*;
use serde_json::{Value, json};

const BOTH: [UsedOn; 2] = [UsedOn::TheLatest, UsedOn::AStale];

fn merged(mine: &Saved, theirs: Saved, used: UsedOn) -> Saved {
    super::merged(mine, theirs, used).saved
}

/// `mine` and `theirs` merged, by their windows.
fn merge(mine: &[Window], theirs: &[Window], used: UsedOn) -> Saved {
    merged(&state(mine), state(theirs), used)
}

fn window(saved: &Saved, n: usize) -> Value {
    serde_json::to_value(&saved.windows[n]).unwrap()
}

#[test]
fn a_window_in_both_is_as_the_older_version_left_it_with_the_layout_only_the_state_knows() {
    let changes = json!([{ "layout": "work", "node": "list", "size": 350.0, "was": "300" }, { "a later": "kind" }]);
    let mine = with(&state(&[("w1", &["a"])]), "/windows/0", "layout", json!("work"));
    let mut mine = with(&mine, "/windows/0", "layout_changes", changes.clone());
    mine = with(&mine, "/windows/0", "changes", json!({"/left": 300}));
    mine = with(&mine, "/windows/0", "terminals", json!({"x": 1}));
    let terminals = json!([{"machine":"m","session":"s","terminal":"t-a","chosen":["work","pin"],"future":42}]);
    let choices = json!([{"layout":"work","active":"right","shown":{"left":window(&mine,0)["selected"]}}]);
    mine = with(&mine, "/windows/0", "block_terminals", terminals.clone());
    mine = with(&mine, "/windows/0", "block_tabs", choices.clone());
    let mut theirs = state(&[("w1", &["a"])]);
    let w = &mut theirs.windows[0];
    (w.width, w.height, w.x, w.y) = (1000.0, 800.0, Some(5), Some(6));
    (w.full_screen, w.sidebar_width, w.sidebar_visible) = (true, 300.0, false);
    for used in BOTH {
        let new = window(&merged(&mine, theirs.clone(), used), 0);
        assert_eq!(
            [&new["width"], &new["height"], &new["x"], &new["y"], &new["full_screen"]],
            [&json!(1000.0), &json!(800.0), &json!(5), &json!(6), &json!(true)]
        );
        assert_eq!([&new["sidebar_width"], &new["sidebar_visible"]], [&json!(300.0), &json!(false)]);
        assert_eq!(new["layout"], json!("work"), "{used:?}");
        assert_eq!(new["layout_changes"], changes, "{used:?}");
        assert_eq!(new["block_terminals"], terminals, "{used:?}");
        assert_eq!(new["block_tabs"], choices, "{used:?}");
        assert_eq!([&new["changes"], &new["terminals"]], [&json!({"/left": 300}), &json!({"x": 1})]);
    }
}

#[test]
fn a_window_only_the_state_has_was_closed_unless_the_copy_was_stale() {
    let (mine, theirs): (&[Window], &[Window]) = (&[("w1", &["a"]), ("w2", &["b"])], &[("w1", &["a"])]);
    assert_eq!(windows(&merge(mine, theirs, UsedOn::TheLatest)), are(&[("w1", "a")]));
    // Behind the ones the person last saw.
    assert_eq!(windows(&merge(mine, theirs, UsedOn::AStale)), are(&[("w2", "b"), ("w1", "a")]));
}

#[test]
fn a_window_without_tabs_only_the_state_has_is_kept_either_way() {
    for used in BOTH {
        let new = merge(&[("w1", &["a"]), ("w2", &[])], &[("w1", &["a"])], used);
        assert_eq!(windows(&new), are(&[("w2", ""), ("w1", "a")]), "{used:?}");
    }
}

#[test]
fn a_window_only_an_open_file_was_in_had_a_tab() {
    let mine = with(
        &state(&[("w1", &["a"]), ("w2", &[])]),
        "",
        "files",
        json!({"viewers": [{"machine": "m", "path": "notes.md", "window": "w2"}]}),
    );
    let closed = merged(&mine, state(&[("w1", &["a"])]), UsedOn::TheLatest);
    assert_eq!(windows(&closed), are(&[("w1", "a")]), "closed with its file, not kept as one without tabs");
    let put_back = merged(&mine, state(&[("w1", &["a"])]), UsedOn::AStale);
    assert_eq!(windows(&put_back), are(&[("w2", ""), ("w1", "a")]));
    assert_eq!(put_back.files.viewers.len(), 1);
}

#[test]
fn a_window_only_the_copy_has_is_kept_either_way() {
    for used in BOTH {
        let new = merge(&[("w1", &["a"])], &[("w1", &["a"]), ("w3", &["c"])], used);
        assert_eq!(windows(&new), are(&[("w1", "a"), ("w3", "c")]), "{used:?}");
    }
}

#[test]
fn a_window_an_older_version_lists_with_no_tab_that_comes_back_is_dropped() {
    // Its only tab was the settings'.
    for used in BOTH {
        let new = merge(&[("w1", &["a"])], &[("w1", &["a"]), ("w3", &[])], used);
        assert_eq!(windows(&new), are(&[("w1", "a")]), "{used:?}");
    }
    // Never the last one.
    let new = merge(&[("w1", &["a"])], &[("w1", &[])], UsedOn::TheLatest);
    assert_eq!(windows(&new), are(&[("w1", "")]));
}

#[test]
fn a_sessions_tabs_are_the_copys_and_after_a_guess_the_states_with_those_only_the_copy_has() {
    let (mine, theirs): (&[Window], &[Window]) = (&[("w1", &["a", "b"])], &[("w1", &["a", "c"])]);
    let latest = merge(mine, theirs, UsedOn::TheLatest);
    assert_eq!((tabs(&latest), windows(&latest)), ("ac".into(), are(&[("w1", "ac")])));
    let guess = merge(mine, theirs, UsedOn::AStale);
    assert_eq!((tabs(&guess), windows(&guess)), ("abc".into(), are(&[("w1", "acb")])));
}

#[test]
fn a_tab_in_both_has_its_splits_as_the_state_has_them_after_a_guess() {
    let split = |ratio: f64| {
        let pane = |id: &str, t: &str| json!({"pane": {"id": id, "terminal": t}});
        json!([{"id": "#0000000000000061", "root": {"split": {
            "id": "#00000000000000d1", "axis": "right", "ratio": ratio,
            "first": pane("#0000000000000061", "t-a"), "second": pane("#0000000000000062", "t-b"),
        }}}])
    };
    let of = |ratio| with(&state(&[("w1", &["a"])]), "/layouts/0", "tabs", split(ratio));
    let ratio =
        |saved: &Saved| serde_json::to_value(saved).unwrap()["layouts"][0]["tabs"][0]["root"]["split"]["ratio"].clone();
    assert_eq!(ratio(&merged(&of(0.25), of(0.75), UsedOn::TheLatest)), json!(0.75));
    assert_eq!(ratio(&merged(&of(0.25), of(0.75), UsedOn::AStale)), json!(0.25));
}

#[test]
fn another_sessions_tabs_only_one_of_the_two_has_are_the_copys_and_after_a_guess_boths() {
    let named = |session: &str| with(&state(&[("w1", &["a"])]), "/layouts/0", "session", json!(session));
    let sessions = |saved: Saved| saved.layouts.into_iter().map(|l| l.session).collect::<Vec<_>>();
    assert_eq!(sessions(merged(&named("x"), named("y"), UsedOn::TheLatest)), ["y"]);
    assert_eq!(sessions(merged(&named("x"), named("y"), UsedOn::AStale)), ["x", "y"]);
}

#[test]
fn a_terminal_is_shown_once_after_a_guess_and_none_is_lost() {
    // The state moved b's terminal into tab a, as a split; the stale copy
    // still has the tab b.
    let split = json!([{"id": "#0000000000000061", "root": {"split": {
        "id": "#00000000000000d1", "axis": "right", "ratio": 0.5,
        "first": {"pane": {"id": "#0000000000000061", "terminal": "t-a"}},
        "second": {"pane": {"id": "#0000000000000062", "terminal": "t-b"}},
    }}}]);
    let both = state(&[("w1", &["a", "b"])]);
    let joined = with(&both, "/layouts/0", "tabs", split);
    let new = merged(&joined, both.clone(), UsedOn::AStale);
    assert_eq!(tabs(&new), "a", "b would show its terminal a second time");
    // The other way about: the older version split a to show a terminal of
    // its own. The state's a is without it, so it isn't known: it gets a tab
    // of its own once its machine lists it.
    let new = merged(&state(&[("w1", &["a"])]), joined, UsedOn::AStale);
    assert_eq!(tabs(&new), "a");
    assert_eq!(new.layouts[0].known, ["t-a"]);
}

/// `saved` with an order of the machines, the groups and a fold, and a star.
fn arranged(saved: &Saved, order: &[&str], star: &str) -> Saved {
    let groups: Vec<Value> = order.iter().map(|s| json!({"machine": s, "session": s})).collect();
    let mut all = with(saved, "", "groups", json!(groups));
    all = with(&all, "/window", "machine_order", json!(order));
    all = with(&all, "/window", "collapsed", json!([star]));
    with(&all, "/window", "star", json!(star))
}

#[test]
fn the_order_folds_and_star_are_the_copys_with_those_only_the_state_has_after_a_guess() {
    let both = state(&[("w1", &["a"])]);
    let (mine, theirs) = (arranged(&both, &["m", "n", "o"], "m"), arranged(&both, &["n", "m"], "n"));
    let order = |s: &Saved| s.groups.iter().map(|g| g.machine.clone()).collect::<String>();
    for (used, want) in [(UsedOn::TheLatest, "nm"), (UsedOn::AStale, "nmo")] {
        let new = merged(&mine, theirs.clone(), used);
        assert_eq!((order(&new), new.window.machine_order.concat()), (want.into(), want.into()), "{used:?}");
        assert_eq!((new.window.star.as_deref(), new.window.collapsed.concat()), (Some("n"), "n".into()));
    }
}

#[test]
fn a_session_hidden_only_before_or_only_there_is_shown_after_a_guess() {
    let hiding = |sessions: &[&str]| {
        let hidden: Vec<Value> = sessions.iter().map(|s| json!({"machine": "m", "session": s})).collect();
        with(&state(&[("w1", &["a"])]), "", "hidden", json!(hidden))
    };
    let hidden = |s: Saved| s.hidden.into_iter().map(|p| p.session).collect::<String>();
    assert_eq!(hidden(merged(&hiding(&["x", "y"]), hiding(&["y", "z"]), UsedOn::TheLatest)), "yz");
    assert_eq!(hidden(merged(&hiding(&["x", "y"]), hiding(&["y", "z"]), UsedOn::AStale)), "y");
}

#[test]
fn a_tab_in_two_windows_is_in_the_one_the_copy_has_it_in() {
    let (mine, theirs): (&[Window], &[Window]) =
        (&[("w1", &["a", "b"]), ("w2", &["c"])], &[("w1", &["a"]), ("w2", &["c", "b"])]);
    for used in BOTH {
        let new = merge(mine, theirs, used);
        assert_eq!(windows(&new), are(&[("w1", "a"), ("w2", "cb")]), "{used:?}");
    }
    // The one it left isn't kept for it, whichever it was.
    let new = merge(&[("w1", &["a"]), ("w2", &["b"])], &[("w1", &["a", "b"])], UsedOn::AStale);
    assert_eq!(windows(&new), are(&[("w1", "ab")]));
}

#[test]
fn files_and_browsers_open_in_either_are_open_after_a_guess_each_once() {
    let opening = |paths: &[&str], first: u64| {
        let viewers: Vec<Value> = paths.iter().map(|p| json!({"machine": "m", "path": p, "window": "w1"})).collect();
        let page = |(n, p): (usize, &&str)| json!({"id": format!("#{:016x}", first + n as u64), "mode": "browse", "url": format!("https://example.com/{p}"), "window": "w1"});
        let browsers: Vec<Value> = paths.iter().enumerate().map(page).collect();
        with(
            &with(&state(&[("w1", &["a"])]), "", "files", json!({"viewers": viewers})),
            "",
            "browsers",
            json!(browsers),
        )
    };
    let open = |s: Saved| {
        let pages = s.browsers.iter().filter_map(|b| b.url.chars().last()).collect::<String>();
        (s.files.viewers.iter().map(|v| v.path.clone()).collect::<String>(), pages)
    };
    let (mine, theirs) = (opening(&["x", "y"], 1), opening(&["y", "z"], 1));
    assert_eq!(open(merged(&mine, theirs.clone(), UsedOn::TheLatest)), ("yz".into(), "yz".into()));
    assert_eq!(open(merged(&mine, theirs, UsedOn::AStale)), ("yzx".into(), "yzx".into()));
}

#[test]
fn keys_only_the_state_has_are_kept_at_every_level() {
    let both = state(&[("w1", &["a"])]);
    let mine = with(&with(&both, "", "themes", json!(["dusk"])), "/window", "zoom", json!(2));
    for used in BOTH {
        let new = serde_json::to_value(merged(&mine, both.clone(), used)).unwrap();
        assert_eq!((&new["themes"], &new["window"]["zoom"]), (&json!(["dusk"]), &json!(2)));
    }
}

#[test]
fn no_more_windows_than_can_open_are_put_back_and_the_front_ones_stay() {
    let ids: Vec<String> = (1..=2 * MAX_WINDOWS).map(|n| format!("w{n}")).collect();
    let names: Vec<String> = (0..2 * MAX_WINDOWS as u8).map(|n| char::from(b'a' + n).to_string()).collect();
    let tabs: Vec<[&str; 1]> = names.iter().map(|n| [n.as_str()]).collect();
    let all: Vec<Window> = ids.iter().zip(&tabs).map(|(id, t)| (id.as_str(), t.as_slice())).collect();
    let (mine, theirs) = all.split_at(MAX_WINDOWS);
    let new = merge(mine, theirs, UsedOn::AStale);
    assert_eq!(new.windows.iter().map(|w| &w.id).collect::<Vec<_>>(), ids[MAX_WINDOWS..].iter().collect::<Vec<_>>());
}

#[test]
fn what_doesnt_fit_after_a_guess_is_counted_and_no_tab_is_lost_with_its_window() {
    let names: Vec<String> = (0..10).map(|n| char::from(b'a' + n).to_string()).collect();
    let tabs_of: Vec<[&str; 1]> = names.iter().map(|n| [n.as_str()]).collect();
    let ids: Vec<String> = (0..10).map(|n| format!("w{}", n + 1)).collect();
    let all: Vec<Window> = ids.iter().zip(&tabs_of).map(|(id, tabs)| (id.as_str(), &tabs[..])).collect();
    let files = |from: usize, to: usize| {
        let viewer = |n: usize| json!({"machine": "m", "path": format!("{n}.md"), "window": "w10"});
        json!({"viewers": (from..to).map(viewer).collect::<Vec<_>>()})
    };
    let mine = with(&state(&all[..5]), "", "files", files(0, 20));
    let theirs = with(&state(&all[5..]), "", "files", files(17, 37));
    let it = super::merged(&mine, theirs, UsedOn::AStale);
    assert_eq!(it.left_out, LeftOut { windows: 2, files: 5 });
    assert_eq!((it.saved.windows.len(), it.saved.files.viewers.len()), (MAX_WINDOWS, MAX_VIEWERS));
    let mut kept: Vec<char> = tabs(&it.saved).chars().collect();
    kept.sort_unstable();
    assert_eq!(kept.into_iter().collect::<String>(), "abcdefghij", "every session's tabs are all there");
}

#[test]
fn tabs_an_older_version_hadnt_drawn_when_it_quit_stay_in_their_windows() {
    let mine: &[Window] = &[("w1", &["a"]), ("w2", &["b", "c"]), ("w3", &["d"])];
    // It quit with none drawn: its windows list none, its layouts all.
    let mut theirs = state(mine);
    for window in &mut theirs.windows {
        (window.tabs, window.selected) = (Vec::new(), None);
    }
    let new = merged(&state(mine), theirs.clone(), UsedOn::TheLatest);
    assert_eq!(windows(&new), are(&[("w1", "a"), ("w2", "bc"), ("w3", "d")]));
    assert_eq!(new.windows, state(mine).windows, "each showing the tab it did");
    // One drawn in another window was moved there, and one in no layout was
    // closed: its window goes with it.
    theirs.windows[0].tabs = state(&[("w1", &["b"])]).windows[0].tabs.clone();
    theirs.layouts[0].tabs.pop();
    let new = merged(&state(mine), theirs, UsedOn::TheLatest);
    assert_eq!(windows(&new), are(&[("w1", "ba"), ("w2", "c")]));
}
