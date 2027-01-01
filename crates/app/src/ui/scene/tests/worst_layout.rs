//! What the largest layout allowed costs: as many arrangements and as many
//! lists built as one with a list of each kind, on focus and in each frame.

use super::*;
use crate::model::counted::{Costs, costs_of};

/// The most blocks a file may have, but for the few round them.
const MANY: usize = 990;

/// `n` lists, of each kind in turn, each with the fields `with` too.
fn lists(n: usize, with: &str) -> Vec<String> {
    let kinds = [
        r#""type": "machines", "folders": false"#,
        r#""type": "files""#,
        r#""type": "machines""#,
        r#""type": "agents", "lists": "window""#,
        r#""type": "agents", "lists": "all""#,
    ];
    kinds.iter().cycle().take(n).map(|kind| format!("{{ {kind}{with} }}")).collect()
}

/// Layouts of as many blocks as a file may have, nearly all of them lists.
fn layouts() -> [(&'static str, String); 7] {
    let all = lists(MANY, "").join(",");
    let beside = |list: String| format!(r#"{{ "type": "row", "children": [{{ "type": "panes" }}, {list}] }}"#);
    let one = |fields: &str| beside(format!(r#"{{ {fields}, "size": 300, "children": [{all}] }}"#));
    let each = |fields: &str| {
        let own = |list: String| format!(r#"{{ "type": "column", {fields}, "children": [{list}] }}"#);
        beside(lists(MANY / 2, "").into_iter().map(own).collect::<Vec<_>>().join(","))
    };
    let floats = lists(MANY, r#", "width": 200, "height": 100"#).join(",");
    let whole = r#"{ "type": "files", "width": { "share": 1 }, "height": { "share": 1 } }"#;
    let sized =
        |n: usize| format!(r#"{{ "type": "files", "at": "top-left", "width": {}, "height": {} }}"#, 60 + n, 1050 - n);
    let of_every_size = (0..MANY - 1).map(sized).collect::<Vec<_>>().join(",");
    [
        ("a column", one(r#""type": "column""#)),
        ("a card", one(r#""type": "column", "card": true"#)),
        ("a stack", one(r#""type": "stack""#)),
        ("floats", format!(r#"{{ "type": "panes", "floats": [{floats}] }}"#)),
        ("floats of every size", format!(r#"{{ "type": "panes", "floats": [{whole}, {of_every_size}] }}"#)),
        ("a card each", each(r#""card": true, "size": 60"#)),
        ("folded columns", each(r#""if-no-room": "fold", "size": 60, "min": 60"#)),
    ]
}

/// The most either pass may cost, whatever the layout.
const MOST: Costs =
    Costs { measured: 0, parsed: 0, arranged: 3, gathered: 30, lists_built: 10, covers_weighed: 100 * MANY };

#[track_caller]
fn assert_within(costs: Costs, most: Costs, what: &str) {
    let within = costs.arranged <= most.arranged
        && costs.gathered <= most.gathered
        && costs.lists_built <= most.lists_built
        && costs.covers_weighed <= most.covers_weighed;
    assert!(within, "{what}: {costs:?}");
}

#[test]
fn focus_costs_the_same_however_many_lists_there_are() {
    for (how, layout) in layouts() {
        let mut w = showing(&layout);
        assert_within(costs_of(|| w.on_focus()), MOST, how);
    }
}

/// A frame of `w` as the window makes one: measured, then drawn.
fn frame(w: &mut T) {
    let measured = geometry(w, &Theme::dark(), (8.0, 20.0));
    w.set_geometry(measured);
    drop(scene(w));
}

#[test]
fn a_frame_costs_the_same_however_many_lists_there_are() {
    for (how, layout) in layouts() {
        let mut w = showing(&layout);
        assert_within(costs_of(|| frame(&mut w)), MOST, how);
        let resized = costs_of(|| {
            w.set_window((1300.0, 800.0), None);
            frame(&mut w);
        });
        assert_within(resized, MOST, &format!("{how}, resized"));
    }
}
