//! Drive Settings using only the controls and rectangles a person can see.
use super::*;
use yori_automation::state::button;

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_editor() {
    let app = Smoke::with_settings("layout-editor", Some("cursor_blink = false\n"), (1280., 900.), &[]);
    app.until_ready();
    app.run("settings.open");
    app.click("Settings: Layouts");
    app.click("Layout: Yori");
    app.click("Layout option: Focus");
    app.until("Focus selected", |s| shows_layout(s, "focus") && button(s, "Duplicate to edit").is_some());
    app.click("Layout: Focus");
    app.click("Layout option: Yori");
    let s = app.until("Yori selected", |s| shows_layout(s, "yori") && button(s, "Duplicate to edit").is_some());
    assert!(button(&s, "Save to layout").is_none());
    app.click("Duplicate to edit");
    app.type_text("desk");
    app.key("enter");
    app.until("the duplicate applied", |s| shows_layout(s, "desk") && button(s, "Save to layout").is_some());
    assert_eq!(text(&app), yori_app::model::layouts::YORIS_FILE);
    app.keep_shot("wide");
    drag_in_preview(&app);
    save_drag(&app);
    pieces(&app);
    narrow(&app);
}

fn text(app: &Smoke) -> String {
    std::fs::read_to_string(app.config.join("layouts/desk/layout.json")).unwrap()
}

fn root(app: &Smoke) -> Value {
    serde_json::from_str::<Value>(&text(app)).unwrap()["root"].take()
}

fn press(app: &Smoke, label: &str) {
    app.key("home");
    for _ in 0..35 {
        let s = app.until(label, |s| button(s, label).is_some());
        let rect = &button(&s, label).unwrap_or_else(|| panic!("missing {label}"))["rect"];
        if rect["height"].as_f64().unwrap() >= 20. {
            app.click_rect(rect);
            return;
        }
        app.input(json!([{"type":"scroll","x":600,"y":500,"rows":3}]));
    }
    panic!("{label} out of view")
}

fn edit(app: &Smoke, label: &str) {
    let before = text(app);
    press(app, label);
    app.until(label, |s| button(s, "Undo").is_some() && text(app) != before);
}

fn drag_in_preview(app: &Smoke) {
    let s = app.state();
    let tile = |label| rect(&button(&s, label).unwrap()["rect"]);
    let (x, y, w, h) = tile("Preview: account");
    let (a, b, width, _) = tile("Preview: machines");
    drag(app, (x + w / 2., y + h / 2.), (a + width / 2., b + 2.));
    app.until("the file has account first", |s| {
        button(s, "Undo").is_some() && root(app)["children"][0]["children"][0]["type"] == "account"
    });
    let changed = text(app);
    app.click("Undo");
    app.until("the drag undone", |s| button(s, "Undo").is_none() && text(app) != changed);
    assert_eq!(text(app), yori_app::model::layouts::YORIS_FILE);
}

fn drag(app: &Smoke, (x, y): (f64, f64), (a, b): (f64, f64)) {
    app.input(json!([
        {"type":"pointer","action":"down","x":x,"y":y},
        {"type":"pointer","action":"move","x":a,"y":b},
        {"type":"pointer","action":"up","x":a,"y":b}
    ]));
}

fn save_drag(app: &Smoke) {
    press(app, "Block: sidebar");
    edit(app, "Increase size");
    assert_eq!(root(app)["children"][0]["size"], 270);
    let s = app.until("size applied", |s| width_of(s, "sidebar") == Some(270.));
    let (x, y, w, h) = rect(&block(&s, "sidebar").unwrap()["slot"]);
    drag(app, (x + w, y + h / 2.), (x + w + 35., y + h / 2.));
    app.until("drag in the window only", |s| width_of(s, "sidebar") == Some(305.));
    assert_eq!(root(app)["children"][0]["size"], 270);
    edit(app, "Save to layout");
    assert_eq!(root(app)["children"][0]["size"], 305);
    edit(app, "Hidden: off");
    app.until("sidebar hidden", |s| width_of(s, "sidebar").is_none());
    edit(app, "Undo");
    app.until("sidebar back", |s| width_of(s, "sidebar") == Some(305.));
}

fn pieces(app: &Smoke) {
    press(app, "Block: panes");
    edit(app, "icon: on");
    edit(app, "Move title earlier");
    let bar = root(app)["children"][1]["children"][1]["children"][0]["bar"].clone();
    assert_eq!(bar[0], "title");
    assert_eq!(bar[1], "state");
    assert!(!bar.as_array().unwrap().contains(&json!("icon")));
    edit(app, "Hide all");
    assert_eq!(root(app)["children"][1]["children"][1]["children"][0]["bar"], json!([]));
    edit(app, "Undo");
    assert_eq!(root(app)["children"][1]["children"][1]["children"][0]["bar"], bar);
}

fn narrow(app: &Smoke) {
    app.key("home");
    app.input(json!([{"type":"window","action":"resize","width":760,"height":760}]));
    app.until("section menu", |s| s["settings"]["menu"]["narrow"] == true);
    app.click("Settings section: Layouts");
    app.click("Settings: Layouts");
    app.keep_shot("narrow");
    app.click("Save as…");
    app.type_text("other");
    app.key("enter");
    app.until("saved as another layout", |s| shows_layout(s, "other") && button(s, "Reset").is_some());
    let before = text(app);
    app.click("Reset");
    app.until("back in Yori", |s| shows_layout(s, "yori") && button(s, "Duplicate to edit").is_some());
    assert_eq!(text(app), before);
    assert!(!app.config.join("layouts/yori/layout.json").exists());
}
