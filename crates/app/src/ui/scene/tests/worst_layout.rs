//! What the largest layout allowed costs: as many arrangements and as many
//! lists built as one with a list of each kind, on focus and in each frame.

use super::{scene, showing};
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
fn layouts() -> [(&'static str, String); 6] {
    let all = lists(MANY, "").join(",");
    let beside = |list: String| format!(r#"{{ "type": "row", "children": [{{ "type": "panes" }}, {list}] }}"#);
    let one = |fields: &str| beside(format!(r#"{{ {fields}, "size": 300, "children": [{all}] }}"#));
    let each = |fields: &str| {
        let own = |list: String| format!(r#"{{ "type": "column", {fields}, "children": [{list}] }}"#);
        beside(lists(MANY / 2, "").into_iter().map(own).collect::<Vec<_>>().join(","))
    };
    let floats = lists(MANY, r#", "width": 200, "height": 100"#).join(",");
    [
        ("a column", one(r#""type": "column""#)),
        ("a card", one(r#""type": "column", "card": true"#)),
        ("a stack", one(r#""type": "stack""#)),
        ("floats", format!(r#"{{ "type": "panes", "floats": [{floats}] }}"#)),
        ("a card each", each(r#""card": true, "size": 60"#)),
        ("folded columns", each(r#""if-no-room": "fold", "size": 60, "min": 60"#)),
    ]
}

/// The most either pass may cost, whatever the layout.
const MOST: Costs = Costs { arranged: 3, gathered: 30, lists_built: 10 };

#[track_caller]
fn assert_within(costs: Costs, most: Costs, what: &str) {
    let within =
        costs.arranged <= most.arranged && costs.gathered <= most.gathered && costs.lists_built <= most.lists_built;
    assert!(within, "{what}: {costs:?}");
}

#[test]
fn focus_costs_the_same_however_many_lists_there_are() {
    for (how, layout) in layouts() {
        let mut w = showing(&layout);
        assert_within(costs_of(|| w.on_focus()), MOST, how);
    }
}

#[test]
fn a_frame_costs_the_same_however_many_lists_there_are() {
    for (how, layout) in layouts() {
        let w = showing(&layout);
        let costs = costs_of(|| drop(scene(&w)));
        assert_within(costs, MOST, how);
    }
}
