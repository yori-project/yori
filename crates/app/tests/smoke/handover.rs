use super::*;
#[path = "handover/composition.rs"]
mod composition;
#[path = "handover/delivery.rs"]
mod delivery;
#[path = "handover/fixture.rs"]
mod fixture;
#[cfg(all(unix, not(target_os = "macos")))]
#[path = "handover/native_ime.rs"]
mod native_ime;

#[test]
#[ignore]
fn handover_preparation() {
    let _clipboard = clipboard_turn();
    let app = Smoke::new("handover_preparation");
    let initial = app.until_ready();
    let source = focused(&initial).unwrap()["id"].as_str().unwrap().to_string();
    app.type_text("printf 'source-ready\\n'\n");
    app.until("source has produced text", |state| {
        pane(state, &source).is_some_and(|pane| shows_line(pane, "source-ready"))
    });
    open(&app, &source);
    app.click("Include recent text");
    app.click("Copy reviewed brief");
    let first = clipboard_text(&app);
    assert!(first.contains("source-ready"), "{first:?}");
    app.key(if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" });
    app.type_text("private review ");
    app.input(json!([{"type": "ime", "preedit": "にほ"}, {"type": "ime", "commit": "日本"}]));
    app.key("enter");
    app.type_text("next steps");
    app.click("Copy reviewed brief");
    assert_eq!(clipboard_text(&app), "private review 日本\nnext steps");
    app.keep_shot("reviewed-brief");
    let state = app.state();
    let start =
        state["buttons"].as_array().unwrap().iter().find(|button| button["label"] == "Edit handover brief").unwrap();
    let (left, top, width, height) = rect(&start["rect"]);
    app.input(json!([{"type": "pointer", "action": "click", "x": left + width / 2.0, "y": top + height / 2.0}]));
    app.type_text("edited ");
    app.click("Copy reviewed brief");
    assert_eq!(clipboard_text(&app), "edited private review 日本\nnext steps");
    check_long_line(&app);
    check_commit_bound(&app);
    let state = app.state();
    assert!(!state.to_string().contains("private review"));
    assert_eq!(state["tabs"].as_array().unwrap().len(), initial["tabs"].as_array().unwrap().len());
    assert!(!shows(pane(&state, &source).unwrap(), "private review"));
    app.key("escape");
    app.until("first escape asks to confirm discarding unsaved brief", |state| {
        state["handover"]["confirm_close"] == true
    });
    app.key("escape");
    app.until("brief closed with source still open", |state| {
        state["handover"].is_null() && pane(state, &source).is_some_and(|pane| pane["state"] == "running")
    });
    app.type_text("printf 'source-still-running\\n'\n");
    app.until("source continues after cancellation", |state| {
        pane(state, &source).is_some_and(|pane| shows_line(pane, "source-still-running"))
    });
}

fn check_long_line(app: &Smoke) {
    app.key(if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" });
    let text = format!("{}tail-review", "日本 e\u{301} 👩‍💻\t".repeat(40));
    app.type_text(&text);
    app.keep_shot("long-line-tail");
    app.key("home");
    app.type_text("start ");
    app.keep_shot("long-line-start");
    app.click("Copy reviewed brief");
    assert_eq!(clipboard_text(app), format!("start {text}"));
    app.key("end");
    app.key("shift-left");
    app.type_text("!");
    app.click("Copy reviewed brief");
    assert_eq!(clipboard_text(app), format!("start {}!", text.strip_suffix('w').unwrap()));
}

fn check_commit_bound(app: &Smoke) {
    app.key(if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" });
    app.input(json!([{"type":"ime", "commit":"日".repeat(30_000)}]));
    app.click("Copy reviewed brief");
    assert_eq!(clipboard_text(app), "日".repeat(21_845));
    app.key("enter");
    app.type_text("é");
    app.click("Copy reviewed brief");
    assert_eq!(clipboard_text(app).len(), 65_536);
    app.key(if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" });
    app.click("Copy reviewed brief");
    assert!(clipboard_text(app).len() <= 65_536);
}

#[test]
#[ignore = "needs a display server and checked handover daemon"]
fn handover_overlay_does_not_send_keys_ime_or_wheel_to_source() {
    let _clipboard = clipboard_turn();
    let app = Smoke::new("handover_overlay_input");
    let source = app.until_ready()["focus"].as_str().unwrap().to_string();
    let received =
        app.bytes_read_then("\\033[?1049h\\033[?1000h\\033[?1006h", "\\033[?1000l\\033[?1006l\\033[?1049l", 1, || {
            open(&app, &source);
            app.type_text("private editor keys");
            app.key("enter");
            app.input(json!([{"type":"ime", "preedit":"にほ"}, {"type":"ime", "commit":"日本"}]));
            let state = app.state();
            let (left, top, width, height) = rect(&pane(&state, &source).unwrap()["terminal_rect"]);
            app.input(json!([{"type":"scroll", "x":left+width/2.0,"y":top+height/2.0,"rows":3}]));
            app.click("Copy reviewed brief");
            assert!(clipboard_text(&app).contains("private editor keys\n日本"));
            app.key("escape");
            app.key("escape");
            app.type_text("x");
        });
    assert_eq!(received, b"x", "only the deliberate post-close key reaches the source");
}

fn clipboard_turn() -> Option<Alone> {
    compositors().is_none().then(Alone::take)
}

pub(super) fn open(app: &Smoke, source: &str) {
    open_review(app, source);
}

fn open_review(app: &Smoke, source: &str) {
    app.input(json!([{"type":"focus", "focused":true}]));
    let state = app.state();
    let (left, top, _, _) = rect(&pane(&state, source).unwrap()["terminal_rect"]);
    app.input(json!([{"type": "pointer", "action": "click", "button": "right", "x": left + 20.0, "y": top + 20.0}]));
    app.until("source pane menu", |state| !state["pane_menu"].is_null());
    app.click("Hand over to another agent");
    app.until("authoritatively observed source and dedicated review window", |state| {
        state["handover"]["phase"] == "editing" && state["handover"]["window_open"] == true
    });
}
