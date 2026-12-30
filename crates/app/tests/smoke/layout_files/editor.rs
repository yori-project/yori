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
    app.until("the account is back at the bottom", |s| {
        button(s, "Undo").is_none()
            && button(s, "Preview: account").is_some_and(|b| rect(&b["rect"]).1 == y)
            && text(app) != changed
    });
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
    app.until("sidebar selected", |s| button(s, "Card: on").is_some());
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
    edit(app, "Default order");
    assert!(root(app)["children"][1]["children"][1]["children"][0].get("bar").is_none());
    edit(app, "spacer: off");
    edit(app, "spacer: off");
    let pane = &root(app)["children"][1]["children"][1]["children"][0];
    assert_eq!(pane["bar"].as_array().unwrap().iter().filter(|p| **p == "spacer").count(), 2);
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

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_editor_sheet() {
    let app = Smoke::with_settings("layout-sheet", Some("cursor_blink = false\n"), (1100., 680.), &[]);
    app.until_ready();
    app.run("settings.open");
    app.click("Settings: Layouts");
    app.click("Layout: Yori");
    app.click("Layout option: Agents");
    let sheet = app.until("editor over Agents", |s| shows_layout(s, "agents") && button(s, "Done").is_some());
    assert!(button(&sheet, "Select an agent").is_none());
    app.keep_shot("agents");
    app.click("Layout: Agents");
    app.click("Layout option: Yori");
    app.until("back in the tab", |s| {
        shows_layout(s, "yori") && button(s, "Layout: Yori").is_some() && button(s, "Done").is_none()
    });
    app.click("Layout: Yori");
    app.click("Layout option: Agents");
    app.until("sheet again", |s| button(s, "Done").is_some());
    app.click("Save as…");
    app.key("escape");
    app.click("Duplicate to edit");
    app.type_text("desk");
    app.key("enter");
    let s = app.until("editing Agents", |s| {
        shows_layout(s, "desk") && button(s, "Done").is_some() && button(s, "Block: picked").is_some()
    });
    let (x, y, w, h) = rect(&button(&s, "Block: agents").unwrap()["rect"]);
    let (a, b, width, height) = rect(&button(&s, "Block: picked").unwrap()["rect"]);
    drag(&app, (x + w / 2., y + h / 2.), (a + width - 2., b + height / 2.));
    app.until("reordered", |s| button(s, "Undo").is_some() && root(&app)["children"][0]["type"] == "terminal");
    app.click("Undo");
    app.until("restored", |s| {
        button(s, "Undo").is_none()
            && button(s, "Block: agents").is_some_and(|b| rect(&b["rect"]).0 == x)
            && root(&app)["children"][0]["type"] == "agents"
    });
    press(&app, "Block: agents");
    edit(&app, "Hide all");
    assert_eq!(root(&app)["children"][0]["pieces"], json!([]));
    app.key("escape");
    app.until("closed", |s| {
        button(s, "Done").is_none()
            && button(s, "Select an agent").is_some()
            && !s["tabs"].as_array().unwrap().iter().any(|tab| tab["kind"] == "settings")
            && shows_layout(s, "desk")
    });
}
