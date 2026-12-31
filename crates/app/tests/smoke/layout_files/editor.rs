//! Exercise the live editor through visible controls and actual window coordinates.
mod browsing;
mod dividers;
mod interaction;

use super::*;
use yori_automation::state::button;

// Other windows mapping over a drag on a shared X display can send native
// pointer motion between the automated move and the preview assertion.
fn editor_window(name: &'static str) -> Smoke {
    let own_x = cfg!(target_os = "linux") && std::env::var_os("YORI_SMOKE_WAYLAND").is_none();
    let settings = Some("theme = \"dark\"\ncursor_blink = false\n");
    let mut app = Smoke::build(name, settings, (1280., 900.), &[], own_x, false);
    app.launch();
    app.until_ready();
    app
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_editor() {
    let app = editor_window("layout-editor");
    open(&app);
    app.keep_shot("landing");
    pick(&app, "Yori", "Focus");
    pick(&app, "Focus", "Yori");
    assert!(button(&app.state(), "Save to layout").is_none());
    duplicate(&app);
    assert_eq!(text(&app), yori_app::model::layouts::YORIS_FILE);
    app.click("Back to Settings");
    app.click("Edit in window");
    move_account(&app);
    resize(&app);
    save_drag(&app);
    pieces(&app);
    move_dock(&app);
    narrow(&app);
}

fn desk(name: &'static str, root: Value) -> Smoke {
    let app = editor_window(name);
    let folder = app.config.join("layouts/desk");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("layout.json"), json!({"format":1,"root":root}).to_string()).unwrap();
    app.until("desk listed", |s| s["window"]["layout"]["names"].to_string().contains("desk"));
    open(&app);
    app
}

fn pick_desk(app: &Smoke) -> Value {
    app.click("Layout: Yori");
    app.click("Layout option: desk");
    app.until("desk loaded", |s| shows_layout(s, "desk") && button(s, "Layout: desk").is_some())
}

fn start(name: &'static str, root: Value) -> Smoke {
    let app = desk(name, root);
    pick_desk(&app);
    app.click("Edit in window");
    app
}

fn open(app: &Smoke) {
    app.run("settings.open");
    app.until("Settings visible", |s| button(s, "Settings: Layouts").is_some());
    app.click("Settings: Layouts");
}

fn pick(app: &Smoke, from: &str, to: &str) {
    app.click(&format!("Layout: {from}"));
    app.click(&format!("Layout option: {to}"));
    app.until(to, |s| shows_layout(s, &to.to_lowercase()) && button(s, "Duplicate to edit").is_some());
}

fn duplicate(app: &Smoke) {
    app.click("Duplicate to edit");
    app.type_text("desk");
    app.key("enter");
    app.until("editing personal copy", |s| shows_layout(s, "desk") && button(s, "Remove block").is_some());
}

fn text(app: &Smoke) -> String {
    std::fs::read_to_string(app.config.join("layouts/desk/layout.json")).unwrap()
}

fn root(app: &Smoke) -> Value {
    serde_json::from_str::<Value>(&text(app)).unwrap()["root"].take()
}

fn select(app: &Smoke, id: &str) {
    app.click("All blocks");
    app.click(&format!("Block: {id}"));
}

fn edit(app: &Smoke, label: &str) {
    let before = text(app);
    app.click(label);
    app.until(label, |s| button(s, "Undo").is_some() && text(app) != before);
}

fn point(app: &Smoke, label: &str) -> (f64, f64) {
    let state = app.state();
    let (x, y, w, h) = rect(&button(&state, label).unwrap_or_else(|| panic!("missing {label}"))["rect"]);
    assert!(w > 0. && h > 0., "{label} clipped");
    (x + w / 2., y + h / 2.)
}

fn drag(app: &Smoke, (x, y): (f64, f64), (a, b): (f64, f64)) {
    app.input(json!([
        {"type":"pointer","action":"down","x":x,"y":y},
        {"type":"pointer","action":"move","x":a,"y":b},
        {"type":"pointer","action":"up","x":a,"y":b}
    ]));
}

fn move_account(app: &Smoke) {
    let from = point(app, "Window block: account");
    let (x, y, w, _) = rect(&block(&app.state(), "machines").unwrap()["slot"]);
    drag(app, from, (x + w / 2., y + 2.));
    app.until("account first", |s| {
        button(s, "Undo").is_some() && root(app)["children"][0]["children"][0]["type"] == "account"
    });
    app.click("Undo");
    app.until("original order", |s| {
        button(s, "Undo").is_none()
            && button(s, "Edits saved").is_some()
            && text(app) == yori_app::model::layouts::YORIS_FILE
    });
    app.click("Window block: machines");
    app.until("live surface selected", |s| button(s, "Folders: on").is_some());
    app.click("Add beside machines");
    assert!(button(&app.state(), "Add tabs").is_none());
    edit(app, "Add files");
    assert!(root(app).to_string().contains("files"));
    app.click("Undo");
    app.until("addition reverted", |s| {
        button(s, "Undo").is_none()
            && button(s, "Edits saved").is_some()
            && text(app) == yori_app::model::layouts::YORIS_FILE
    });
}

fn resize(app: &Smoke) {
    select(app, "sidebar");
    app.until("sidebar selected", |s| button(s, "Card: on").is_some());
    edit(app, "Increase size");
    let before = text(app);
    let (x, y) = point(app, "Resize sidebar");
    let aim = x + 34.75;
    app.input(json!([
        {"type":"pointer","action":"down","x":x,"y":y},
        {"type":"pointer","action":"move","x":aim,"y":y}
    ]));
    app.until("whole-pixel preview", |s| {
        button(s, "Resize sidebar").is_some_and(|b| {
            let (left, _, width, _) = rect(&b["rect"]);
            left + width / 2. == 305.
        })
    });
    assert_eq!(text(app), before);
    app.input(json!([{"type":"pointer","action":"up","x":aim,"y":y}]));
    app.until("one committed resize", |s| width_of(s, "sidebar") == Some(305.) && button(s, "Undo").is_some());
    assert_eq!(root(app)["children"][0]["size"], 305);
    edit(app, "Undo");
    assert_eq!(text(app), before);
    app.keep_shot("wide");
}

fn save_drag(app: &Smoke) {
    app.click("Back to Settings");
    let (x, y, w, h) = rect(&block(&app.state(), "sidebar").unwrap()["slot"]);
    drag(app, (x + w, y + h / 2.), (x + w + 35., y + h / 2.));
    app.until("window change", |s| width_of(s, "sidebar") == Some(305.) && button(s, "Save to layout").is_some());
    assert_eq!(root(app)["children"][0]["size"], 270);
    app.click("Edit in window");
    app.keep_shot("pending");
    edit(app, "Save to layout");
    assert_eq!(root(app)["children"][0]["size"], 305);
    edit(app, "Hidden: off");
    app.until("sidebar hidden", |s| width_of(s, "sidebar").is_none());
    select(app, "chat");
    app.until("out-of-view block selected", |s| button(s, "Hidden: off").is_some());
    select(app, "sidebar");
    edit(app, "Hidden: on");
    app.until("restored by name", |s| width_of(s, "sidebar") == Some(305.));
}

fn pane_bar(app: &Smoke) -> Value {
    root(app)["children"][1]["children"][1]["children"][0]["bar"].clone()
}

fn pieces(app: &Smoke) {
    select(app, "panes");
    app.click("Pieces");
    let before = text(app);
    drag(app, point(app, "icon"), point(app, "title"));
    app.until("sample reordered", |s| button(s, "Undo").is_some() && pane_bar(app)[2] == "icon");
    edit(app, "Undo");
    assert_eq!(text(app), before);
    edit(app, "icon: on");
    edit(app, "Move title earlier");
    let bar = pane_bar(app);
    assert_eq!(bar[0], "title");
    assert_eq!(bar[1], "state");
    assert!(!bar.as_array().unwrap().contains(&json!("icon")));
    edit(app, "Hide all");
    assert_eq!(pane_bar(app), json!([]));
    edit(app, "Undo");
    assert_eq!(pane_bar(app), bar);
    for _ in 0..2 {
        app.click("Add piece");
        edit(app, "Add spacer");
    }
    assert_eq!(pane_bar(app).as_array().unwrap().iter().filter(|p| **p == "spacer").count(), 2);
    app.keep_shot("pieces");
    edit(app, "Default order");
    let pane = &root(app)["children"][1]["children"][1]["children"][0];
    assert!(pane.get("bar").is_none() && pane.get("drop-order").is_none());
}

fn move_dock(app: &Smoke) {
    let (x, y) = point(app, "Move inspector");
    let dx = if x < 640. { 315. } else { -315. };
    drag(app, (x, y), (x + dx, y - 80.));
    assert_eq!(point(app, "Move inspector"), (x + dx, y - 80.));
}

fn narrow(app: &Smoke) {
    app.click("Layout actions");
    app.click("Save as…");
    app.type_text("other");
    app.key("enter");
    app.until("saved as another layout", |s| shows_layout(s, "other") && button(s, "Back to Settings").is_some());
    app.input(json!([{"type":"window","action":"resize","width":700,"height":760}]));
    app.until("narrow window", |s| s["window"]["width"] == 700.0);
    select(app, "sidebar");
    let top = point(app, "Back to Settings").1;
    let dock = point(app, "Move inspector").1;
    for label in ["Resize sidebar", "Add beside sidebar"] {
        let y = point(app, label).1;
        assert!(y > top + 36. && y < dock - 36., "{label} must be clear of both cards");
    }
    app.keep_shot("narrow");
    app.key("end");
    let (_, y) = point(app, "Hidden: off");
    assert!(y < point(app, "Remove block").1);
    app.key("home");
    app.edit_settings("theme = \"light\"\ncursor_blink = false\n");
    app.until("Yori Light", |s| s["theme"]["name"] == "Yori Light");
    app.keep_shot("light");
    let before = text(app);
    app.click("Layout actions");
    app.click("Reset");
    app.until("back in Yori", |s| shows_layout(s, "yori") && button(s, "Duplicate to edit").is_some());
    assert_eq!(text(app), before);
    assert!(!app.config.join("layouts/yori/layout.json").exists());
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_editor_without_panes() {
    let app = Smoke::with_settings("layout-continuation", Some("cursor_blink = false\n"), (1280., 800.), &[]);
    app.until_ready();
    open(&app);
    pick(&app, "Yori", "Focus");
    pick(&app, "Focus", "Agents");
    let state = app.until("over Agents", |s| button(s, "Done").is_some());
    assert!(button(&state, "Select an agent").is_some());
    assert!(button(&state, "All blocks").is_none());
    assert!(button(&state, "Move inspector").is_none());
    assert!(button(&state, "Window block: agents").is_none());
    pick(&app, "Agents", "Yori");
    assert!(button(&app.state(), "Save as…").is_some());
    assert!(button(&app.state(), "Back to Settings").is_none());
    pick(&app, "Yori", "Agents");
    app.click("Duplicate to edit");
    app.key("escape");
    duplicate(&app);
    assert!(button(&app.state(), "Select an agent").is_none());
    app.click("Window block: agents");
    app.keep_shot("agents");
    app.click("All blocks");
    app.keep_shot("tree");
    app.click("Block: agents");
    let before = text(&app);
    let (x, y) = point(&app, "Resize agents");
    app.input(
        json!([{"type":"pointer","action":"down","x":x,"y":y},{"type":"pointer","action":"move","x":x+61.,"y":y}]),
    );
    app.key("escape");
    app.input(json!([{"type":"pointer","action":"up","x":x+61.,"y":y}]));
    assert_eq!(text(&app), before);
    app.click("All blocks");
    app.key("escape");
    app.click("Pieces");
    edit(&app, "Hide all");
    assert_eq!(root(&app)["children"][0]["pieces"], json!([]));
    app.key("escape");
    app.until("editor closed", |s| {
        button(s, "Done").is_none()
            && button(s, "Select an agent").is_some()
            && !s["tabs"].as_array().unwrap().iter().any(|t| t["kind"] == "settings")
            && shows_layout(s, "desk")
    });
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_editor_input_isolation() {
    let app = Smoke::with_settings("layout-input", None, (1280., 800.), &[]);
    app.until_ready();
    let folder = app.config.join("layouts/desk");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("layout.json"),
        r#"{"format":1,"root":{"type":"row","children":[
        {"type":"terminal","id":"pin","shows":"chosen","size":350},{"type":"panes"}]}}"#,
    )
    .unwrap();
    app.until("desk listed", |s| s["window"]["layout"]["names"].to_string().contains("desk"));
    assert_eq!(app.try_run("layout.switch", &["desk"])["ok"], true);
    let state = app.until("desk selected", |s| shows_layout(s, "desk") && width_of(s, "pin").is_some());
    app.click_rect(&block(&state, "pin").unwrap()["content"]);
    app.key("enter");
    app.until("live terminal in block", |s| focused(s).is_some_and(|p| p["tab"].is_null()));
    let seen = app.bytes_read_then("\\033[?1000h\\033[?1006h", "\\033[?1000l\\033[?1006l", 1, || {
        open(&app);
        app.click("Edit in window");
        let (x, y) = point(&app, "Window block: pin");
        app.input(json!([
            {"type":"pointer","action":"click","x":x,"y":y},
            {"type":"scroll","x":x,"y":y,"rows":3},
            {"type":"ime","preedit":"に"},{"type":"ime","commit":"日本"}
        ]));
        app.type_text("private keys");
        app.key("enter");
        app.key("escape");
        app.until("back on Layouts", |s| button(s, "Edit in window").is_some());
        // Shift lets Yori focus the pane without reporting this click to the program.
        app.input(json!([{"type":"pointer","action":"click","mods":["shift"],"x":x,"y":y}]));
        app.until("terminal focused", |s| focused(s).is_some_and(|p| p["state"] == "running"));
        app.type_text("x");
    });
    assert_eq!(seen, b"x", "only the deliberate post-edit key reaches the terminal");
}
