//! Layout selection, with and without a visible Settings pane.
use super::*;

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn browse_then_edit_a_custom_layout() {
    let app = desk("browse-desk", json!({"type":"panes"}));
    pick(&app, "Yori", "Focus");
    pick(&app, "Focus", "Agents");
    assert!(button(&app.state(), "Select an agent").is_some());
    app.click("Select an agent");
    assert!(app.state()["new_tab_menu"].is_object());
    app.key("escape");
    app.key("cmd-k");
    app.type_text("switch layout");
    assert_eq!(app.state()["jump"]["query"], "switch layout");
    app.key("escape");
    pick(&app, "Agents", "Yori");
    assert!(button(&app.state(), "Save as…").is_some());
    pick_desk(&app);
    assert!(button(&app.state(), "Edit in window").is_some());
    app.click("Edit in window");
    pick(&app, "desk", "Agents");
    assert!(button(&app.state(), "Move inspector").is_some());
    app.click("Done");
    assert!(button(&app.state(), "Select an agent").is_some());
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn a_picked_agent_takes_keys_and_scroll_behind_the_bar() {
    let app = editor_window("browse-agent");
    app.type_text("printf '\\033]7501;state=working:app=indexer\\033\\\\'\n");
    app.until("one agent", |s| crate::agents::section(s).len() == 1);
    open(&app);
    pick(&app, "Yori", "Agents");
    app.click("Select an agent");
    app.key("enter");
    app.until("agent focused", |s| focused(s).is_some_and(|p| p["tab"].is_null() && p["state"] == "running"));
    app.type_text("seq 1 300\n");
    let s = app.until("agent output", |s| focused(s).is_some_and(|p| drew_line(p, "300")));
    let (x, y, w, h) = rect(&focused(&s).unwrap()["rect"]);
    app.input(json!([{"type":"scroll","x":x+w/2.,"y":y+h/2.,"rows":-100}]));
    app.until("agent scrolled", |s| focused(s).is_some_and(|p| p["scroll"]["at_bottom"] == false));
    pick(&app, "Agents", "Yori");
    assert!(button(&app.state(), "Save as…").is_some());
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn picker_stays_open_with_another_group_active() {
    let app = desk("picker-pair", json!({"type":"row","children":[{"type":"panes"},{"type":"panes","id":"other"}]}));
    let state = pick_desk(&app);
    let (x, y, _, _) = rect(&block(&state, "other").unwrap()["content"]);
    app.input(json!([{"type":"pointer","action":"click","x":x+20.,"y":y+20.}]));
    app.key("cmd-t");
    let other = app.until("second group active", |s| {
        block(s, "other").is_some_and(|b| b["keyboard"] == true) && focused(s).is_some()
    });
    app.click("Edit in window");
    let tab = &focused(&other).unwrap()["tab"];
    let index = other["tabs"].as_array().unwrap().iter().position(|t| t["id"] == *tab).unwrap();
    app.run(&format!("tab.select-{}", index + 1));
    assert_eq!(block(&app.state(), "other").unwrap()["keyboard"], true);
    app.click("Layout: desk");
    assert!(button(&app.state(), "Layout option: Agents").is_some());
    app.click("Layout option: Agents");
    app.until("Agents toolbar", |s| shows_layout(s, "agents") && button(s, "Layout: Agents").is_some());
    app.click("Layout: Agents");
    assert!(button(&app.state(), "Layout option: Yori").is_some());
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn no_panes_picker_can_close_or_start_editing() {
    let app = desk("picker-bare", json!({"type":"agents"}));
    pick_desk(&app);
    assert!(button(&app.state(), "Move inspector").is_none());
    app.click("Edit in window");
    assert!(button(&app.state(), "Move inspector").is_some());
    app.click("Done");
    app.run_with("layout.switch", &["yori"]);
    app.until("Yori visible", |s| shows_layout(s, "yori") && button(s, "Layout: desk").is_none());
    open(&app);
    pick(&app, "Yori", "Agents");
    let (browsing, scale) = app.pixels_now("browsing");
    app.click("Done");
    app.until("Agents active", |s| button(s, "Select an agent").is_some() && button(s, "Done").is_none());
    let (closed, after) = app.pixels_now("closed");
    for (x, y) in [(80., 500.), (500., 720.), (1080., 610.)] {
        assert_eq!(pixel(&browsing, scale, x, y), pixel(&closed, after, x, y), "scrim at {x},{y}");
    }
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn appearance_and_jump_switch_without_editing() {
    let app = editor_window("switch-only");
    app.run("settings.open");
    app.click("Settings: Appearance");
    app.click("Layout: Yori");
    app.click("Layout option: Agents");
    let agents = app.until("clean Agents", |s| shows_layout(s, "agents") && button(s, "Select an agent").is_some());
    assert!(button(&agents, "Move inspector").is_none());
    app.key("cmd-k");
    app.type_text("switch layout");
    app.click("Switch layout");
    app.type_text("yori");
    app.key("enter");
    let yori = app.until("back from Agents", |s| {
        shows_layout(s, "yori") && s["jump"].is_null() && button(s, "Settings: Layouts").is_some()
    });
    assert!(button(&yori, "Move inspector").is_none());
    app.click("Settings: Layouts");
    app.run("layout.duplicate");
    app.type_text("desk");
    app.key("enter");
    app.until("regular duplicate stays on landing", |s| {
        shows_layout(s, "desk") && button(s, "Edit in window").is_some()
    });
}
