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

#[test]
fn a_folded_sidebar_blocks_a_drag_even_with_an_open_sibling_beyond_it() {
    let w = editor(
        r#"{"type":"row","children":[
        {"type":"empty","size":120},{"type":"machines","min":180,"size":240,"folded":true},{"type":"panes"}
    ]}"#,
    );
    let places = w.places();
    let nodes = tree(&w).nodes();
    assert!(places.get("machines").unwrap().folded);
    assert!(places.spot("machines").unwrap().within.w > 0.);
    for (i, side) in [(0, Side::Right), (1, Side::Left), (1, Side::Right), (2, Side::Left)] {
        assert!(Divider::at(&w, &places, &nodes[i], side).is_none(), "{i} {side:?}");
        assert!(divider::visible(&w, &places, &nodes[i]).is_empty());
    }
}

#[test]
fn a_panel_has_a_divider_only_while_it_shares_space() {
    use crate::model::blocks::{Asks, arrange};
    let w = editor(
        r#"{"type":"row","padding":0,"children":[
        {"type":"panes"},{"type":"chat","gap":0,"size":360,"if-no-room":{"cover":760}}
    ]}"#,
    );
    let nodes = tree(&w).nodes();
    for width in [760., 700.] {
        let places = arrange(tree(&w), (width, 700.), &Asks::default());
        assert!(places.get("chat").unwrap().open().is_some());
        for (i, side) in [(0, Side::Right), (1, Side::Left)] {
            assert_eq!(Divider::at(&w, &places, &nodes[i], side).is_some(), width >= 760.);
        }
    }
}

#[test]
fn fixed_on_a_folded_rest_block_uses_the_initial_size() {
    let mut w = editor(
        r#"{"type":"row","children":[
        {"type":"machines","size":"rest","folded":true},{"type":"panes"}
    ]}"#,
    );
    w.layouts.copies.editor.selected = Some("machines".into());
    w.layouts.copies.editor.menu = None;
    assert!(w.places().get("machines").unwrap().folded);
    let s = render(&w, 1280., 13.);
    assert_eq!(button(&s, "Fixed").target, target(&w, Press::Change("machines".into(), Property::Fixed(300.))));
}

fn rest_beside_drag_edge() -> T {
    let mut root = row(json!(240), json!("rest"));
    root["children"][0]["drag-edge"] = json!("right");
    let w = editor(&root.to_string());
    assert_eq!(tree(&w).nodes()[1].size_gap, 6.);
    w
}

#[test]
fn a_rest_preview_excludes_the_adjacent_handle_gap() {
    let mut w = rest_beside_drag_edge();
    w.set_window((1280., 900.), None);
    let divider = Divider::at(&w, &w.places(), &tree(&w).nodes()[1], Side::Left).unwrap();
    let (preview, _) = divider.drag(&w, (80., 0.)).unwrap();
    assert_eq!(preview.pixels, 1280. - 24. - 320. - 6.);
}

#[test]
fn the_file_maximum_does_not_include_the_handle_gap() {
    use crate::model::layouts::editor::MAX_SIZE;
    let mut w = rest_beside_drag_edge();
    w.set_window((MAX_SIZE + 240. + 24. + 6., 900.), None);
    let divider = Divider::at(&w, &w.places(), &tree(&w).nodes()[1], Side::Left).unwrap();
    let (preview, _) = divider.drag(&w, (-50., 0.)).unwrap();
    assert_eq!(preview.delta, 0.);
    assert_eq!(preview.pixels, MAX_SIZE);
}

#[test]
fn measuring_and_drawing_fixed_reuses_the_scene_placement() {
    let mut w = rest_beside_drag_edge();
    w.layouts.copies.editor.selected = Some("b".into());
    with_look(None, |look, fonts| {
        let mut s = Scene { places: w.places().into(), ..Scene::default() };
        let mut canvas = Canvas { s: &mut s, look, fonts };
        // The compact inspector omits the separate overview and footer hint.
        let dock = Rect::new(20., 150., 364., 200.);
        let costs = crate::model::counted::costs_of(|| {
            inspector::draw(&mut canvas, &w, dock, selected(&w));
        });
        button(&s, "Fixed");
        assert_eq!(costs.arranged, 0);
    });
}
