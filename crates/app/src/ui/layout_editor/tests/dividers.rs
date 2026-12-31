use super::divider::Divider;
use super::*;
use crate::model::layouts::editor::Edit;
use serde_json::{Value, json};

fn sizes(root: Value, id: &str, side: Side, delta: f32) -> Vec<Value> {
    let mut w = editor(&root.to_string());
    w.set_window((1280., 900.), None);
    let node = tree(&w).walk().find(|n| n.id.as_str() == id).unwrap();
    let divider = Divider::at(&w, &w.places(), node, side).unwrap();
    let (_, edit) = divider.drag(&w, (delta, delta)).unwrap();
    w.edit_layout(edit);
    let request = w.layouts.copies.take_asked().pop().unwrap();
    let file = prepare(&request).unwrap().layout;
    let saved: Value = serde_json::from_str(&file.text).unwrap();
    saved["root"]["children"].as_array().unwrap().iter().map(|c| c["size"].clone()).collect()
}

fn row(a: Value, b: Value) -> Value {
    json!({"type":"row","padding":12,"children":[
        {"type":"empty","id":"a","size":a},{"type":"empty","id":"b","size":b,"gap":10}
    ]})
}

#[test]
fn left_of_rest_writes_its_fixed_neighbour() {
    assert_eq!(sizes(row(json!(240), json!("rest")), "b", Side::Left, 80.), [json!(320), json!("rest")]);
}

#[test]
fn right_of_rest_writes_its_fixed_neighbour() {
    assert_eq!(sizes(row(json!("rest"), json!(240)), "a", Side::Right, 80.), [json!("rest"), json!(160)]);
}

#[test]
fn between_two_rest_only_the_selection_becomes_fixed() {
    for (id, side, expected) in
        [("a", Side::Right, [json!(703), json!("rest")]), ("b", Side::Left, [json!("rest"), json!(543)])]
    {
        assert_eq!(sizes(row(json!("rest"), json!("rest")), id, side, 80.), expected);
    }
}

#[test]
fn two_fixed_sizes_keep_their_sum() {
    assert_eq!(sizes(row(json!(240), json!(1006)), "a", Side::Right, 80.), [json!(320), json!(926)]);
}

#[test]
fn vertical_drag_skips_hidden_and_respects_both_limits() {
    let column = json!({"type":"column","padding":0,"children":[{"type":"empty","id":"a","size":300,"max":450,"min":150},
        {"type":"empty","hidden":true,"gap":0},{"type":"panes","id":"b","min":500,"gap":0,"size":"rest"}]});
    for (d, px) in [(230., 400), (-350., 150)] {
        assert_eq!(sizes(column.clone(), "b", Side::Top, d), [json!(px), Value::Null, json!("rest")]);
    }
}

#[test]
fn the_adjacent_drag_gap_is_not_added_to_the_file_size() {
    let mut root = row(json!(240), json!(1006));
    root["children"][0]["drag-edge"] = json!("right");
    assert_eq!(sizes(root, "a", Side::Right, 80.), [json!(320), json!(926)]);
}

#[test]
fn preview_and_pair_round_a_half_pixel_once() {
    let w = editor(&row(json!(240), json!(1006)).to_string());
    let node = &tree(&w).nodes()[0];
    let divider = Divider::at(&w, &w.places(), node, Side::Right).unwrap();
    let (preview, edit) = divider.drag(&w, (80.5, 0.)).unwrap();
    assert_eq!(preview.delta, 81.);
    assert_eq!(preview.pixels, 321.);
    assert_eq!(edit, Edit::ResizePair { first: ("a".into(), 321., None), second: ("b".into(), 925., None) });
}

#[test]
fn a_rest_block_previews_its_share_with_another_rest() {
    let mut w = editor(
        r#"{"type":"row","padding":0,"children":[{"type":"empty","size":240},
        {"type":"panes","gap":0,"size":"rest"},{"type":"empty","gap":0,"size":"rest"}]}"#,
    );
    w.set_window((1280., 900.), None);
    let node = &tree(&w).nodes()[1];
    let divider = Divider::at(&w, &w.places(), node, Side::Left).unwrap();
    let (preview, _) = divider.drag(&w, (80., 0.)).unwrap();
    assert_eq!(preview.pixels, 480.);
}

#[test]
fn preview_stays_visible_when_already_at_the_limit() {
    let mut root = row(json!(240), json!("rest"));
    root["children"][0]["max"] = json!(240);
    let w = editor(&root.to_string());
    let divider = Divider::at(&w, &w.places(), &tree(&w).nodes()[0], Side::Right).unwrap();
    let (preview, _) = divider.drag(&w, (100., 0.)).unwrap();
    assert_eq!(preview.delta, 0.);
    assert_eq!(preview.pixels, 240.);
}
