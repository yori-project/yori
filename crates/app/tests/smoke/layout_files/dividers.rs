//! Real window coordinates, on-disk sizes and the very next solved positions.
use super::*;

fn row(left: Value, right: Value) -> Value {
    json!({"type":"row","padding":12,"children":[
        {"type":"empty","size":left,"id":"left"},
        {"type":"panes","size":right,"min":1,"gap":10,"id":"right"}
    ]})
}

fn handles(app: &Smoke, id: &str) -> Vec<(f64, f64)> {
    let label = format!("Resize {id}");
    let s = app.state();
    let mut hits: Vec<_> = s["buttons"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["label"] == label)
        .map(|b| {
            let (x, y, w, h) = rect(&b["rect"]);
            (x + w / 2., y + h / 2.)
        })
        .collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    hits
}

fn check_drag(app: &Smoke, from: (f64, f64), id: &str, expected: &[Value]) {
    let before = text(app);
    let (x, y) = from;
    let aim = x + 80.;
    app.input(json!([{"type":"pointer","action":"down","x":x,"y":y},{"type":"pointer","action":"move","x":aim,"y":y}]));
    assert!(handles(app, id).iter().any(|p| p.0 == aim), "preview at {aim}");
    assert_eq!(text(app), before);
    app.input(json!([{"type":"pointer","action":"up","x":aim,"y":y}]));
    let s = app.until("one drag saved", |s| button(s, "Undo").is_some());
    let children = root(app)["children"].as_array().unwrap().clone();
    let sizes: Vec<_> = children.iter().map(|c| c["size"].clone()).collect();
    assert_eq!(sizes, expected);
    assert!(handles(app, id).iter().any(|p| p.0 == aim), "divider at {aim}");
    let last = children.last().unwrap()["id"].as_str().unwrap();
    let (x, _, w, _) = rect(&block(&s, last).unwrap()["content"]);
    let end = 1280. - root(app)["padding"].as_f64().unwrap_or(0.);
    assert_eq!(x + w, end, "no empty space after the final block");
    app.click("Undo");
    app.until("one Undo restores the file", |s| {
        button(s, "Undo").is_none() && button(s, "Edits saved").is_some() && text(app) == before
    });
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn left_of_rest_moves_the_fixed_neighbour() {
    let app = start("left-rest", row(json!(240), json!("rest")));
    select(&app, "right");
    check_drag(&app, point(&app, "Resize right"), "right", &[json!(320), json!("rest")]);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn right_of_rest_moves_the_fixed_neighbour() {
    let app = start("right-rest", row(json!("rest"), json!(240)));
    select(&app, "left");
    check_drag(&app, point(&app, "Resize left"), "left", &[json!("rest"), json!(160)]);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn fixed_pair_shares_one_undo_and_excludes_gap_and_padding() {
    let app = start("fixed-pair", row(json!(400), json!(846)));
    select(&app, "left");
    check_drag(&app, point(&app, "Resize left"), "left", &[json!(480), json!(766)]);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn either_edge_of_a_middle_block_can_move() {
    let app = start(
        "middle-rest",
        json!({"type":"row","padding":0,"children":[
            {"type":"empty","size":240},{"type":"panes","id":"middle","gap":0,"size":"rest"},
            {"type":"panes","id":"last","gap":0,"size":"rest"}
        ]}),
    );
    select(&app, "middle");
    let edges = handles(&app, "middle");
    assert_eq!(edges.len(), 2);
    check_drag(&app, edges[0], "middle", &[json!(320), json!("rest"), json!("rest")]);
    check_drag(&app, edges[1], "middle", &[json!(240), json!(600), json!("rest")]);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn fixed_keeps_the_current_size() {
    let app = start("fixed-current", row(json!(240), json!("rest")));
    select(&app, "right");
    edit(&app, "Fixed");
    assert_eq!(root(&app)["children"][1]["size"], 1006);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn right_sidebar_is_clear_of_the_inspector() {
    let app = start("dock-sidebar", serde_json::from_str::<Value>(WORK).unwrap()["root"].clone());
    select(&app, "right");
    assert!(point(&app, "Move inspector").0 < 640.);
    let width = width_of(&app.state(), "right").unwrap();
    let (x, y) = point(&app, "Resize right");
    drag(&app, (x, y), (x - 50., y));
    app.until("right resized", |s| width_of(s, "right") == Some(width + 50.));
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn breadcrumb_selects_a_container_in_one_click() {
    let app = start("crumb", serde_json::from_str::<Value>(WORK).unwrap()["root"].clone());
    select(&app, "machines");
    app.click("right");
    assert!(button(&app.state(), "Resize right").is_some());
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn preview_stops_at_the_neighbours_minimum() {
    use crate::part2::pixels_near;
    let mut children = row(json!(400), json!(846));
    children["children"][1]["min"] = json!(806);
    let app = start("drag-clamp", children);
    select(&app, "left");
    let (x, y) = point(&app, "Resize left");
    let aim = x + 100.;
    app.input(json!([{"type":"pointer","action":"down","x":x,"y":y},{"type":"pointer","action":"move","x":aim,"y":y}]));
    let expected = x + 40.;
    assert_eq!(point(&app, "Resize left").0, expected);
    let accent = rgb(app.state()["theme"]["ui"]["accent"].as_str().unwrap());
    let (shot, scale) = app.pixels_now("clamped");
    assert!(pixels_near(&shot, scale, (expected - 2., 200., 4., 100.), accent, 8) > 300);
    app.input(json!([{"type":"pointer","action":"up","x":aim,"y":y}]));
    app.until("size committed", |s| button(s, "Undo").is_some());
    assert_eq!(root(&app)["children"][0]["size"], 440);
    assert_eq!(root(&app)["children"][1]["size"], 806);
    assert_eq!(point(&app, "Resize left").0, expected);
    let before = text(&app);
    let (x, y) = point(&app, "Resize left");
    app.input(json!([{"type":"pointer","action":"down","x":x,"y":y},{"type":"pointer","action":"move","x":aim,"y":y}]));
    let (shot, scale) = app.pixels_now("already-clamped");
    assert!(pixels_near(&shot, scale, (expected - 2., 200., 4., 100.), accent, 8) > 300);
    app.input(json!([{"type":"pointer","action":"up","x":aim,"y":y}]));
    assert_eq!(text(&app), before);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn a_top_edge_under_the_toolbar_tracks_a_vertical_drag() {
    let app = start(
        "upper-edge",
        json!({"type":"column","padding":0,"children":[{"type":"empty","size":90},
        {"type":"panes","gap":0},{"type":"account","gap":0,"size":{"content":1}}]}),
    );
    select(&app, "account");
    let height = rect(&block(&app.state(), "account").unwrap()["slot"]).3;
    edit(&app, "Fixed");
    assert_eq!(root(&app)["children"][2]["size"].as_f64(), Some(height.round()));
    select(&app, "panes");
    let mut edges = handles(&app, "panes");
    edges.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(edges.len(), 2);
    let (x, y) = edges[0];
    drag(&app, (x, y), (x, y + 80.));
    app.until("top divider moved", |s| button(s, "Edits saved").is_some() && root(&app)["children"][0]["size"] == 170);
}
