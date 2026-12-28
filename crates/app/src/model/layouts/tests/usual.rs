//! What a file leaves out, and the rules that take an example.

use super::*;
use crate::model::blocks::Places;

fn placed(root: &str, size: (f32, f32), asks: &Asks) -> Places {
    let mut tree = tree(root);
    tree.inset = Default::default();
    arrange(&tree, size, asks)
}

fn widths(places: &Places, ids: &[&str]) -> Vec<Option<f32>> {
    ids.iter().map(|id| places.spot(id).map(|spot| spot.slot.w)).collect()
}

#[test]
fn a_node_without_a_name_is_called_by_its_type_and_numbered_where_that_is_taken() {
    let tree = tree(
        r#"{ "type": "row", "children": [
            { "type": "agents" }, { "type": "agents" }, { "type": "files", "id": "agents-2" }, { "type": "panes" }
        ] }"#,
    );
    let names: Vec<&str> = tree.nodes().iter().map(|node| node.id.as_str()).collect();
    assert_eq!(names, ["agents", "agents-3", "agents-2", "panes"]);
}

#[test]
fn a_chat_without_room_does_what_it_says() {
    // Beside panes of at least 400, in 700.
    let chat = |without_room: &str| {
        let root = format!(
            r#"{{ "type": "row", "children": [
                {{ "type": "panes", "min": 400 }},
                {{ "type": "chat", "size": 360, "min": 360, "gap": 0, "if-no-room": {without_room} }}
            ] }}"#
        );
        placed(&root, (700.0, 500.0), &Asks::default())
    };
    let closed = chat(r#""close""#);
    assert_eq!(widths(&closed, &["panes", "chat"]), [Some(700.0), None]);
    assert_eq!(widths(&chat(r#""fold""#), &["panes", "chat"]), [Some(656.0), Some(44.0)]);
    assert_eq!(chat(r#""shrink""#).spot("chat").unwrap().content.w, 360.0);
    let covers = chat(r#"{ "cover": 760 }"#);
    assert_eq!(covers.spot("panes").unwrap().content.w, 700.0);
    assert_eq!(covers.spot("chat").unwrap().content.x, 340.0);
}

#[test]
fn the_higher_priority_keeps_its_room_longer() {
    let root = r#"{ "type": "row", "children": [
        { "type": "agents", "id": "b", "size": 300, "min": 200, "priority": 50 },
        { "type": "agents", "id": "a", "size": 300, "min": 200, "priority": 60, "gap": 0 },
        { "type": "panes", "min": 400, "gap": 0 }
    ] }"#;
    let at = |width| widths(&placed(root, (width, 500.0), &Asks::default()), &["a", "b"]);
    assert_eq!(at(850.0), [Some(250.0), Some(200.0)]);
    assert_eq!(at(700.0), [Some(256.0), Some(44.0)]);
}

#[test]
fn the_dragged_node_has_the_start_of_the_gap_and_a_size_leaves_the_gap_out() {
    let nodes = tree(
        r#"{ "type": "row", "children": [
            { "type": "agents", "id": "a", "size": 300, "drag-edge": "right" },
            { "type": "agents", "id": "b", "size": 200, "min": { "inside": 100 }, "padding": 5 },
            { "type": "panes" }
        ] }"#,
    );
    let [a, b, panes] = nodes.nodes() else { panic!("three nodes") };
    assert_eq!((a.size, a.inset.right), (Length::Fixed(300.0), 4.0));
    assert_eq!((b.size, b.inset.left, b.gap), (Length::Fixed(206.0), 11.0, 0.0));
    assert_eq!(b.least, 116.0, "100 inside its own margins and the gap's");
    assert_eq!(panes.gap, 10.0, "the theme's");
}

#[test]
fn agents_are_every_one_only_where_there_are_no_panes_or_the_file_says() {
    let every = |root: &str| tree(root).nodes()[0].draws.every_agent;
    assert!(every(r#"{ "type": "row", "children": [{ "type": "agents" }] }"#));
    assert!(!every(r#"{ "type": "row", "children": [{ "type": "agents" }, { "type": "panes" }] }"#));
    assert!(every(r#"{ "type": "row", "children": [{ "type": "agents", "lists": "all" }, { "type": "panes" }] }"#));
}

#[test]
fn a_column_of_lists_is_a_card_and_one_with_panes_is_not() {
    let card = |children: &str| tree(&format!(r#"{{ "type": "column", "children": [{children}] }}"#)).draws.card;
    assert!(card(r#"{ "type": "agents" }, { "type": "account" }"#));
    assert!(!card(r#"{ "type": "agents" }, { "type": "panes" }"#));
}

#[test]
fn a_group_is_at_least_what_is_in_it_and_nothing_for_what_closes() {
    let root = r#"{ "type": "row", "children": [
        { "type": "column", "id": "group", "children": [
            { "type": "row", "children": [{ "type": "panes" }, { "type": "chat" }] }, { "type": "agents" }
        ] },
        { "type": "panes" }
    ] }"#;
    assert_eq!(tree(root).nodes()[0].least, 200.0);
}

#[test]
fn a_float_is_where_and_as_large_as_it_says() {
    let root = r#"{ "type": "panes", "floats": [
        { "type": "agents", "at": "top-right", "x": 16, "y": 8, "width": 280, "height": { "share": 0.5 } }
    ] }"#;
    let places = placed(root, (1000.0, 600.0), &Asks::default());
    let agents = places.spot("agents").unwrap().slot;
    assert_eq!((agents.x, agents.y, agents.w, agents.h), (704.0, 8.0, 280.0, 300.0));
}

#[test]
fn every_block_hidden_is_an_empty_window_and_no_mistake() {
    let places =
        placed(r#"{ "type": "panes", "hidden": true }"#, (900.0, 600.0), &Asks::default().with("panes", Ask::Closed));
    assert_eq!(places.open(crate::model::blocks::Block::Panes).count(), 0);
}
