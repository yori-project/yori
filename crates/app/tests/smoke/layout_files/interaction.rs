//! Input belongs to the topmost control in the live layout editor.
use super::*;

fn editing(name: &'static str) -> Smoke {
    let app = editor_window(name);
    open(&app);
    duplicate(&app);
    app
}

fn pointer(app: &Smoke, action: &str, (x, y): (f64, f64)) {
    app.input(json!([{"type":"pointer","action":action,"x":x,"y":y}]));
}

fn resize_window(app: &Smoke, width: u32, height: u32) {
    app.input(json!([{"type":"window","action":"resize","width":width,"height":height}]));
    app.until("window resized", |s| s["window"]["width"] == width as f64 && s["window"]["height"] == height as f64);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn dropdown_owns_shortcuts() {
    let app = editing("edit-dropdown");
    let tabs = app.state()["tabs"].as_array().unwrap().len();
    app.click("Layout: desk");
    for key in ["cmd-t", "cmd-w", "cmd-d", "cmd-k"] {
        app.key(key);
        let s = app.state();
        assert!(button(&s, "Layout option: Yori").is_some(), "{key}");
        assert_eq!(s["tabs"].as_array().unwrap().len(), tabs);
    }
    app.key("escape");
    assert!(button(&app.state(), "Back to Settings").is_some());
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn naming_owns_shortcuts() {
    let app = editing("edit-naming");
    let tabs = app.state()["tabs"].as_array().unwrap().len();
    app.click("Layout actions");
    app.click("Duplicate");
    app.type_text("other");
    for key in ["cmd-w", "cmd-t", "cmd-d"] {
        app.key(key);
        let s = app.state();
        assert_eq!(s["jump"]["query"], "other", "{key}");
        assert_eq!(s["tabs"].as_array().unwrap().len(), tabs);
    }
    app.key("cmd-k");
    assert!(app.state()["jump"].is_null());
    assert!(button(&app.state(), "Back to Settings").is_some());
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn tree_rows_survive_until_the_drop() {
    let app = editing("edit-tree");
    app.click("All blocks");
    let (x, y) = point(&app, "Block: machines");
    let to = (x, y - 12.);
    pointer(&app, "down", point(&app, "Block: account"));
    assert!(button(&app.state(), "Block: machines").is_some());
    pointer(&app, "move", to);
    assert!(button(&app.state(), "Block: machines").is_some());
    assert_eq!(app.state()["window"]["cursor"], "grabbing");
    app.keep_task_shot("smoke", "drop");
    pointer(&app, "up", to);
    app.until("account above machines", |s| {
        button(s, "Undo").is_some() && root(&app)["children"][0]["children"][0]["type"] == "account"
    });
    assert!(button(&app.state(), "Block: machines").is_none());
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn escape_dismisses_the_mistake_above_the_menu() {
    let app = editing("edit-card");
    std::fs::write(app.config.join("layouts/desk/layout.json"), "{").unwrap();
    app.until("broken file", |s| s["window"]["layout"]["card"].is_object());
    app.click("All blocks");
    app.key("escape");
    let s = app.state();
    assert!(s["window"]["layout"]["card"].is_null());
    assert!(button(&s, "Block: machines").is_some());
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn escape_dismisses_the_notice_above_the_editor() {
    let app = editing("edit-notice");
    let folder = app.config.join("layouts/bare");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("layout.json"), r#"{"format":1,"root":{"type":"panes","bar":[]}}"#).unwrap();
    app.until("bare listed", |s| s["window"]["layout"]["names"].to_string().contains("bare"));
    app.run_with("layout.switch", &["bare"]);
    app.until("hidden indicators", |s| s["window"]["layout"]["notice"].is_string());
    app.key("escape");
    let s = app.state();
    assert!(s["window"]["layout"]["notice"].is_null());
    assert!(button(&s, "Back to Settings").is_some());
}

fn terminal_under_editor(name: &'static str) -> Smoke {
    let app = editing(name);
    app.run("tab.select-1");
    app.input(json!([{"type":"focus","focused":true}]));
    app.until("terminal under editor", |s| {
        button(s, "Back to Settings").is_some() && focused(s).is_some_and(|p| p["state"] == "running")
    });
    app
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn only_naming_uses_the_input_method() {
    let app = terminal_under_editor("edit-ime");
    assert_eq!(app.state()["window"]["ime_allowed"], false);
    app.click("Layout actions");
    app.click("Duplicate");
    app.until("naming allows composition", |s| s["window"]["ime_allowed"] == true);
    app.input(json!([{"type":"ime","commit":"日本"}]));
    assert_eq!(app.state()["jump"]["query"], "日本");
    app.key("escape");
    app.until("editor took back input", |s| s["window"]["ime_allowed"] == false);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn no_focus_reports_to_the_underlying_terminal() {
    let app = terminal_under_editor("edit-focus");
    for focused in [true, false, true] {
        app.input(json!([{"type":"focus","focused":focused}]));
        assert_eq!(app.state()["window"]["focus_reported"], false);
    }
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn files_cannot_hover_or_open_behind_the_editor() {
    let app = editing("edit-files");
    let tabs = app.state()["tabs"].as_array().unwrap().len();
    app.input(json!([{"type":"files","action":"over","x":700,"y":330}]));
    let over = app.state()["window"]["files_over"].clone();
    app.input(json!([{"type":"files","action":"drop","x":700,"y":330,"paths":[app.config.join("settings.toml")]}]));
    assert_eq!(app.until_settled()["tabs"].as_array().unwrap().len(), tabs);
    assert_eq!(over, false);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn add_side_stays_open_and_edge_plus_reanchors_it() {
    let app = editing("edit-side");
    select(&app, "sidebar");
    app.click("Add block");
    let left = point(&app, "Left");
    app.click("Left");
    assert_eq!(point(&app, "Left"), left);
    app.click("Left");
    assert_eq!(point(&app, "Left"), left);
    app.click("Add beside sidebar");
    assert_ne!(point(&app, "Left"), left);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn an_active_resize_is_cancelled_by_a_window_resize() {
    let app = editing("edit-cancel");
    select(&app, "sidebar");
    let (x, y) = point(&app, "Resize sidebar");
    pointer(&app, "down", (x, y));
    pointer(&app, "move", (x + 25., y));
    assert_eq!(point(&app, "Resize sidebar").0, x + 25.);
    resize_window(&app, 1200, 840);
    assert_eq!(point(&app, "Resize sidebar").0, x);
    pointer(&app, "up", (x + 25., y));
    assert_eq!(text(&app), yori_app::model::layouts::YORIS_FILE);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn a_window_resize_cancels_a_piece_drag() {
    let app = editing("edit-cancel-piece");
    select(&app, "panes");
    app.click("Pieces");
    pointer(&app, "down", point(&app, "icon"));
    pointer(&app, "move", point(&app, "title: on"));
    assert_eq!(app.state()["window"]["cursor"], "grabbing");
    resize_window(&app, 1200, 840);
    assert_ne!(app.state()["window"]["cursor"], "grabbing");
    pointer(&app, "up", point(&app, "title: on"));
    assert_eq!(text(&app), yori_app::model::layouts::YORIS_FILE);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn a_small_motion_does_not_preview_or_collapse() {
    let app = editing("edit-threshold");
    resize_window(&app, 700, 760);
    select(&app, "sidebar");
    let (x, y) = point(&app, "Resize sidebar");
    pointer(&app, "down", (x, y));
    pointer(&app, "move", (x + 4., y));
    assert_eq!(point(&app, "Resize sidebar"), (x, y));
    assert!(button(&app.state(), "Remove block").is_some());
    pointer(&app, "up", (x + 4., y));
    assert_eq!(text(&app), yori_app::model::layouts::YORIS_FILE);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn dock_does_not_jump_when_the_window_grows() {
    let app = editing("edit-dock");
    drag(&app, point(&app, "Move inspector"), (2000., 1600.));
    let at = point(&app, "Move inspector");
    resize_window(&app, 1400, 960);
    assert_eq!(point(&app, "Move inspector"), at);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn tree_scroll_settles_when_the_window_grows() {
    let app = editing("edit-scroll");
    resize_window(&app, 900, 360);
    app.click("All blocks");
    let top = point(&app, "Block: panes");
    app.key("end");
    assert_ne!(point(&app, "Block: panes").1, top.1);
    resize_window(&app, 900, 800);
    resize_window(&app, 900, 360);
    assert_eq!(point(&app, "Block: panes"), top);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn cursors_follow_the_held_control() {
    let app = editing("edit-cursors");
    pointer(&app, "move", point(&app, "Edits saved"));
    assert_eq!(app.state()["window"]["cursor"], "default");
    let dock = point(&app, "Move inspector");
    pointer(&app, "down", dock);
    assert_eq!(app.state()["window"]["cursor"], "grabbing");
    pointer(&app, "up", dock);
    for (id, cursor) in [("sidebar", "colresize"), ("machines", "rowresize")] {
        select(&app, id);
        let at = point(&app, &format!("Resize {id}"));
        pointer(&app, "move", at);
        assert_eq!(app.state()["window"]["cursor"], cursor);
        pointer(&app, "down", at);
        pointer(&app, "move", (at.0 + 40., at.1 + 40.));
        assert_eq!(app.state()["window"]["cursor"], cursor);
        app.key("escape");
        pointer(&app, "up", at);
    }
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn move_side_stays_open() {
    let app = editing("edit-move");
    select(&app, "sidebar");
    app.click("Layout actions");
    app.click("Move sidebar beside…");
    app.click("Bottom");
    assert!(button(&app.state(), "Block: panes").is_some());
    app.click("Top");
    app.click("Top");
    assert!(button(&app.state(), "Block: panes").is_some());
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn piece_drop_across_a_row_lights_both_the_row_and_sample() {
    use crate::part2::pixels_near;
    let app = editing("edit-row");
    select(&app, "panes");
    app.click("Pieces");
    let before = text(&app);
    let (x, y) = point(&app, "title: on");
    let s = app.state();
    let slot = rect(&button(&s, "title").unwrap()["rect"]);
    let accent = rgb(s["theme"]["ui"]["accent"].as_str().unwrap());
    pointer(&app, "down", point(&app, "icon"));
    pointer(&app, "move", (x, y));
    let (shot, scale) = app.pixels_now("reorder");
    assert!(pixels_near(&shot, scale, slot, accent, 8) > 100);
    assert!(pixels_near(&shot, scale, (x - 140., y + 12., 210., 12.), accent, 8) > 150);
    assert_eq!(text(&app), before);
    pointer(&app, "up", (x, y));
    app.until("dropped on switch", |s| button(s, "Undo").is_some() && pane_bar(&app)[2] == "icon");
}
