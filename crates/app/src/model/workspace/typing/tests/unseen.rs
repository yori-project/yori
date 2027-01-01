//! A terminal nobody can see for its size, its place or what is over it takes
//! nothing and keeps its size.

use super::super::super::effect::Effect;
use super::super::super::layouts::tests::show;
use super::super::super::tests::{T, connected, driving, geometry, inputs, start_answered, structured};
use crate::model::blocks::NodeId;
use crate::model::commands::Command;
use crate::model::layout::PaneId;
use crate::model::workspace::Geometry;

const BESIDE_A_LIST: &str = r#"{ "type": "row", "children": [
    { "type": "panes", "min": 0 },
    { "type": "agents", "id": "list", "gap": 0, "size": 300, "max": 5000, "drag-edge": "left" }
] }"#;

/// Layouts whose panes have a place and can't be seen in it.
const UNSEEN: &[(&str, &str)] = &[
    ("no size", r#"{ "type": "row", "children": [{ "type": "panes", "size": 0, "min": 0 }] }"#),
    ("a sliver", r#"{ "type": "row", "children": [{ "type": "panes", "size": 40, "min": 0 }] }"#),
    ("all padding", r#"{ "type": "panes", "padding": 5000 }"#),
    (
        "off the window",
        r#"{ "type": "row", "children": [
            { "type": "machines", "size": 5000, "min": 5000, "if-no-room": "shrink" }, { "type": "panes", "min": 400 }
        ] }"#,
    ),
    (
        "past the end of its column",
        r#"{ "type": "row", "children": [
            { "type": "column", "size": 100, "min": 0, "children": [{ "type": "row", "children": [
                { "type": "machines", "size": 400, "min": 400, "if-no-room": "shrink" }, { "type": "panes", "min": 400 }
            ] }] },
            { "type": "files" }
        ] }"#,
    ),
    (
        "under a list",
        r#"{ "type": "panes", "floats": [
            { "type": "machines", "width": { "share": 1 }, "height": { "share": 1 } }
        ] }"#,
    ),
    (
        "under two halves",
        r#"{ "type": "panes", "floats": [
            { "type": "machines", "at": "left", "width": { "share": 0.5 }, "height": { "share": 1 } },
            { "type": "column", "at": "right", "width": { "share": 0.5 }, "height": { "share": 1 }, "card": true,
              "children": [{ "type": "empty" }] }
        ] }"#,
    ),
];

/// Layouts some of whose panes' cells show.
const SEEN: &[&str] = &[
    r#"{ "type": "row", "children": [{ "type": "panes", "size": 90, "min": 0 }] }"#,
    r#"{ "type": "panes", "floats": [
        { "type": "machines", "at": "left", "width": { "share": 0.9 }, "height": { "share": 1 } }
    ] }"#,
    // Nothing is drawn over it.
    r#"{ "type": "panes", "floats": [
        { "type": "empty", "width": { "share": 1 }, "height": { "share": 1 } }
    ] }"#,
];

fn file(root: &str) -> String {
    format!(r#"{{ "format": 1, "root": {root} }}"#)
}

fn window() -> (T, PaneId) {
    let mut w = connected(None, vec![]);
    let pane = driving(&mut w);
    w.panes.get_mut(&pane).unwrap().presence.lead = true;
    (w, pane)
}

/// `w` measured with each cell a little wider than its terminals have heard.
fn measure(w: &mut T) {
    let g = geometry();
    let pane_area = w.placement().pane_area(&g.insides());
    w.set_geometry(Geometry { pane_area, cell_w: g.cell_w + 1.0, ..g });
}

/// How often `w` then tells the daemon `pane`'s size.
fn sizes_told(w: &mut T, pane: PaneId) -> usize {
    w.take_effects();
    measure(w);
    w.take_effects().iter().filter(|e| matches!(e, Effect::Resize { pane: p, .. } if *p == pane)).count()
}

#[track_caller]
fn assert_unseen(w: &mut T, pane: PaneId, how: &str) {
    assert_eq!((w.layout.stored_focus(), w.keyboard_pane()), (Some(pane), None), "{how}");
    assert!(w.shown_panes().is_empty() && !w.is_shown(pane) && w.looked_at().is_none(), "{how}");
    w.take_effects();
    assert_eq!(w.type_bytes(b"x".to_vec()), None, "{how}");
    assert!(!w.keys_to(pane, b"\r".to_vec()) && !w.paste_to(pane, b"pasted".to_vec()), "{how}");
    assert!(w.send_command(pane, "make").is_err(), "{how}");
    assert_eq!(inputs(&w.take_effects(), pane), Vec::<Vec<u8>>::new(), "{how}");
    assert_eq!(sizes_told(w, pane), 0, "{how}");
}

#[test]
fn a_pane_with_a_place_nobody_can_see_takes_nothing() {
    for (how, root) in UNSEEN {
        let (mut w, pane) = window();
        show(&mut w, &file(root));
        assert_unseen(&mut w, pane, how);
    }
}

#[test]
fn a_pane_dragged_to_nothing_loses_the_keyboard_until_it_is_dragged_back() {
    let (mut w, pane) = window();
    show(&mut w, &file(BESIDE_A_LIST));
    assert_eq!(w.keyboard_pane(), Some(pane));
    let list = NodeId::from("list");
    w.drag_node(&list, 5000.0);
    assert_unseen(&mut w, pane, "dragged to nothing");
    w.drag_node(&list, 300.0);
    assert_eq!(w.keyboard_pane(), Some(pane));
}

#[test]
fn a_pane_seen_in_part_is_typed_into_and_sized() {
    for root in SEEN {
        let (mut w, pane) = window();
        show(&mut w, &file(root));
        assert_eq!(w.keyboard_pane(), Some(pane), "{root}");
        w.take_effects();
        assert!(w.keys_to(pane, b"x".to_vec()));
        assert_eq!(inputs(&w.take_effects(), pane), [b"x"]);
        assert_eq!(sizes_told(&mut w, pane), 1, "{root}");
    }
}

#[test]
fn of_two_panes_the_one_a_float_covers_takes_nothing() {
    let (mut w, left) = window();
    w.run(Command::SplitRight, &[]).unwrap();
    let (right, _) = start_answered(&mut w, None);
    let half = r#"{ "type": "panes", "floats": [
        { "type": "machines", "at": "right", "width": { "share": 0.5 }, "height": { "share": 1 } }
    ] }"#;
    show(&mut w, &file(half));
    assert_eq!((w.layout.stored_focus(), w.keyboard_pane()), (Some(right), None));
    assert!(w.shown_pane(left).is_some() && w.shown_pane(right).is_none());
    w.focus(left);
    assert_eq!(w.keyboard_pane(), Some(left));
}

#[test]
fn a_covered_pane_hears_its_size_once_what_covers_it_goes() {
    let (mut w, pane) = window();
    show(&mut w, &file(r#"{ "type": "panes" }"#));
    w.run(Command::SplitRight, &[]).unwrap();
    start_answered(&mut w, None);
    let left_half = r#"{ "type": "panes", "floats": [
        { "type": "machines", "at": "left", "width": { "share": 0.5 }, "height": { "share": 1 } }
    ] }"#;
    show(&mut w, &file(left_half));
    assert_eq!(sizes_told(&mut w, pane), 0);
    let area = w.win().geometry.unwrap().pane_area;
    show(&mut w, &file(r#"{ "type": "panes" }"#));
    assert_eq!(sizes_told(&mut w, pane), 1, "though the panes are measured as before");
    assert_eq!(w.win().geometry.unwrap().pane_area, area);
}

const RIGHT_COVERED: &str = r#"{ "type": "panes", "floats": [
    { "type": "machines", "at": "right", "width": { "share": 0.5 }, "height": { "share": 1 } }
] }"#;

/// The terminals `w` attaches, and the size each is given last.
fn attached(w: &mut T) -> Vec<(String, u16)> {
    let effects = w.take_effects();
    let resized = |of: PaneId| {
        let sizes = effects.iter().filter_map(|e| match e {
            Effect::Resize { pane, size, .. } if *pane == of => Some(size.cols),
            _ => None,
        });
        sizes.last()
    };
    let attached = effects.iter().filter_map(|e| match e {
        Effect::Attach { pane, terminal, size, .. } => {
            Some((terminal.as_str().to_string(), resized(*pane).unwrap_or(size.cols)))
        }
        _ => None,
    });
    attached.collect()
}

/// A window showing [`RIGHT_COVERED`], whose machine then lists a tab split
/// in two, and the pane of each half.
fn listed_split() -> (T, PaneId, PaneId) {
    let mut w = connected(None, vec![]);
    show(&mut w, &file(RIGHT_COVERED));
    measure(&mut w);
    w.take_effects();
    w.on_sessions(vec![structured("api", &["left", "right"], &[&["left", "right"]])]);
    let of = |w: &T, name: &str| {
        let is_it = |p: &crate::model::pane::Pane| p.terminal.as_ref().is_some_and(|t| t.as_str() == name);
        *w.panes.iter().find(|(_, p)| is_it(p)).unwrap().0
    };
    let (left, right) = (of(&w, "left"), of(&w, "right"));
    w.focus(left);
    (w, left, right)
}

#[test]
fn a_covered_pane_listed_attaches_only_once_it_can_be_seen() {
    let (mut w, ..) = listed_split();
    let first = attached(&mut w);
    assert_eq!(first.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["left"]);
    show(&mut w, &file(r#"{ "type": "panes" }"#));
    measure(&mut w);
    let then = attached(&mut w);
    assert_eq!(then.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["right"]);
    assert_ne!(then[0].1, 80, "at the size it has there");
}

#[test]
fn a_covered_pane_attaches_once_it_is_zoomed() {
    let (mut w, _, right) = listed_split();
    w.take_effects();
    w.toggle_zoom(Some(right)).unwrap();
    assert_eq!(w.keyboard_pane(), Some(right));
    assert_eq!(attached(&mut w).len(), 1);
}

#[test]
fn a_covered_pane_attaches_once_its_neighbour_is_gone() {
    let (mut w, ..) = listed_split();
    w.take_effects();
    let mut sessions = super::super::super::tests::listed_again(w.local_sessions());
    let alone = structured("api", &["right"], &[&["right"]]);
    sessions[0].terminals = alone.terminals;
    sessions[0].structure = alone.structure;
    w.on_sessions(sessions);
    assert_eq!(attached(&mut w).len(), 1);
}
