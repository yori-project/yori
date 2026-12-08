//! The `strip_drag` smoke check: while a tab or a group is dragged, the strip
//! scrolls only while the pointer is at or past one of its ends, steadily
//! for as long as it stays there, and never for where what's dragged
//! landed; once it's dropped the selected tab is kept in view as usual. A
//! tab lifts once moved and lands where it's let go, its slot following the
//! pointer meanwhile.
//! On the smoke suite's own framework (`smoke.rs`).

use super::*;

fn tabs(s: &Value) -> Vec<Value> {
    s["tabs"].as_array().cloned().unwrap_or_default()
}

fn scroll(s: &Value) -> f64 {
    s["strip"]["scroll"].as_f64().unwrap()
}

/// Where tab `id` is in the strip's order.
fn place(s: &Value, id: &Value) -> usize {
    tabs(s).iter().position(|t| t["id"] == *id).unwrap_or_else(|| panic!("no tab {id}: {}", s["strip"]))
}

fn in_view(s: &Value, id: &Value) -> bool {
    tabs(s).iter().any(|t| t["id"] == *id && t["in_view"] == true)
}

/// The tab drawn at `x`, if any.
fn under(s: &Value, x: f64) -> Value {
    let at = tabs(s).into_iter().find(|t| {
        t["rect"].is_object() && {
            let r = rect(&t["rect"]);
            x >= r.0 && x < r.0 + r.2
        }
    });
    at.map(|t| t["id"].clone()).unwrap_or(Value::Null)
}

fn pointer(app: &Smoke, action: &str, x: f64, y: f64) {
    app.input(json!([{"type": "pointer", "action": action, "x": x, "y": y}]));
}

/// Press tab `id` and move it a little: lifted (a press alone lifts nothing).
fn lift(app: &Smoke, id: &Value, x: f64, y: f64) -> Value {
    pointer(app, "down", x, y);
    pointer(app, "move", x + 8.0, y);
    app.until("the tab lifted", |s| s["strip"]["drag"]["tab"] == *id)
}

/// Lift tab `id` and take it onto the tab at the strip's right end, the
/// pointer still inside the strip: the point it is held at, once its slot
/// is there, and the state then.
fn drag_to_the_right_end(app: &Smoke, id: &Value) -> ((f64, f64), Value) {
    let s = app.state();
    let from = rect(&tabs(&s)[place(&s, id)]["rect"]);
    let y = from.1 + from.3 / 2.0;
    // Lifted, it shows its title, and the tabs after it make way.
    let s = lift(app, id, from.0 + 5.0, y);
    let strip = rect(&s["strip"]["rect"]);
    let right = strip.0 + strip.2;
    // The last tab with something of it inside the strip's right end.
    let end = tabs(&s)
        .iter()
        .rposition(|t| t["rect"].is_object() && rect(&t["rect"]).0 <= right - 8.0)
        .expect("a tab at the strip's right end");
    assert!(end > place(&s, id), "the strip overflows past the lifted tab: {}", s["strip"]);
    let e = rect(&tabs(&s)[end]["rect"]);
    let x = (e.0 + e.2 / 2.0).min(right - 2.0);
    pointer(app, "move", x, y);
    // Its slot (`tabs[].rect` while lifted) under the pointer there.
    let s = app.until("the dragged tab's slot at the strip's right end", |s| under(s, x) == *id);
    ((x, y), s)
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn strip_drag() {
    // The narrowest window: 12 terminals' tabs (the most a check opens)
    // overflow its strip.
    let mut app = Smoke::with_settings("strip-drag", Some("cursor_blink = false\n"), (640.0, 480.0), &[]);
    app.until_ready();
    // A second session, started elsewhere, for a second group later.
    std::fs::create_dir_all(app.root.join("h").join("docs-site")).unwrap();
    let folder = Some(app.root.join("h").join("docs-site"));
    let what = StartTerminal {
        session: None,
        folder,
        command: None,
        size: Size::new(80, 24),
        keep: Some(false),
        conversation: None,
    };
    let client = app.client();
    let started = app.runtime.block_on(async { tokio::time::timeout(WAIT, client.start(what)).await });
    let second = started.expect("started in time").expect("started").session.as_str().to_string();
    // 11 tabs in the first launch's session: more than the strip holds.
    const TABS: usize = 11;
    for n in 2..=TABS {
        app.run("tab.new");
        app.until("the new tab", |s| tabs(s).len() == n);
    }
    app.run("tab.select-1");
    let s = app.until("11 tabs, the first shown, every pane running", |s| {
        tabs(s).len() == TABS
            && s["active_tab"] == s["tabs"][0]["id"]
            && s["panes"].as_array().unwrap().iter().all(|p| p["state"] == "running")
    });
    assert!(tabs(&s).iter().filter(|t| t["in_view"] == false).count() >= 2, "the strip overflows: {}", s["strip"]);
    let strip = rect(&s["strip"]["rect"]);
    let (left, right) = (strip.0, strip.0 + strip.2);
    assert!(s["strip"]["drag"].is_null(), "{}", s["strip"]);

    // A tab dragged onto the tab at the strip's right end, the pointer
    // held still inside the strip: it lands there, part of it (or the
    // room the selected tab is given) past the end, and the strip stays
    // where it was, so the dragged tab is still the one under the pointer.
    let dragged = s["tabs"][3]["id"].clone();
    let before = scroll(&s);
    let ((x, y), s) = drag_to_the_right_end(&app, &dragged);
    assert_eq!(scroll(&s), before, "the strip never scrolls for where the dragged tab landed: {}", s["strip"]);
    assert_eq!(under(&s, x), dragged, "the dragged tab under the pointer: {}", s["tabs"]);
    // Nor later: nothing more is drawn, and no timer is left running.
    let s = app.until_settled();
    assert_eq!(scroll(&s), before, "{}", s["strip"]);
    assert_eq!(under(&s, x), dragged, "{}", s["tabs"]);
    assert_eq!(s["strip"]["drag"]["tab"], dragged, "still dragged: {}", s["strip"]);
    // Dropped there, the pointer not moving: the selected tab is brought
    // into view, as ever.
    pointer(&app, "up", x, y);
    let s = app.until("the dropped tab in view", |s| s["strip"]["drag"].is_null() && in_view(s, &dragged));
    assert_eq!(s["active_tab"], dragged);
    assert!(place(&s, &dragged) > 3, "it landed where it was let go: {}", s["strip"]);
    assert!(scroll(&s) > before, "the strip scrolled for the selected tab once dropped: {}", s["strip"]);

    // Dragged past the strip's right end and held there: the strip
    // scrolls, and goes on scrolling with the pointer still, the tab's
    // slot at the end of its group; then nothing more is drawn.
    let was = (place(&s, &dragged), scroll(&s));
    let from = rect(&tabs(&s)[was.0]["rect"]);
    lift(&app, &dragged, from.0 + 5.0, y);
    pointer(&app, "move", right + 10.0, y);
    app.until("the strip scrolling, the slot at its group's end", |s| {
        scroll(s) > was.1 && s["drag"]["target"] == json!({"strip": null})
    });
    let s = app.until_settled();
    assert!(scroll(&s) > was.1, "{}", s["strip"]);
    assert!(in_view(&s, &dragged), "scrolled on to the strip's end, the pointer still: {}", s["tabs"]);
    pointer(&app, "up", right + 10.0, y);
    let s = app.until("dropped at the end", |s| s["strip"]["drag"].is_null());
    assert_eq!(place(&s, &dragged), TABS - 1, "landed at its group's end: {}", s["strip"]);
    assert!(in_view(&s, &dragged), "the selected tab in view: {}", s["tabs"]);
    assert_eq!(s["active_tab"], dragged);

    // Past the left end it scrolls back, the slot at the first place of
    // its group.
    let from = rect(&tabs(&s)[TABS - 1]["rect"]);
    let first = s["tabs"][0]["id"].clone();
    lift(&app, &dragged, from.0 + 5.0, y);
    pointer(&app, "move", left - 10.0, y);
    app.until("the strip back at its start, the slot first", |s| {
        scroll(s) == 0.0 && s["drag"]["target"] == json!({"strip": first})
    });
    pointer(&app, "up", left - 10.0, y);
    let s = app.until("dropped at the start", |s| s["strip"]["drag"].is_null());
    assert_eq!(place(&s, &dragged), 0, "landed first in its group: {}", s["strip"]);
    assert!(in_view(&s, &dragged), "{}", s["tabs"]);

    // A group dragged by its label behaves the same way. The second
    // session opened: its group after the first's, at the strip's end.
    let r = app.try_run("session.open", &[&second]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("two groups", |s| {
        tabs(s).len() == TABS + 1 && s["strip"]["groups"].as_array().is_some_and(|g| g.len() == 2)
    });
    app.run("tab.select-1");
    app.until("the first tab shown", |s| s["active_tab"] == s["tabs"][0]["id"]);
    // To the strip's start, so the first group's label is whole.
    pointer(&app, "move", left + 40.0, y);
    app.input(json!([{"type": "scroll", "x": left + 40.0, "y": y, "rows": -50}]));
    let s = app.until("the strip at its start", |s| scroll(s) == 0.0 && s["strip"]["groups"][0]["rect"].is_object());
    let first = s["strip"]["groups"][0]["session"].clone();
    let first_tab = s["tabs"][0]["id"].clone();
    let label = rect(&s["strip"]["groups"][0]["rect"]);
    pointer(&app, "down", label.0 + label.2 / 2.0, y);
    app.until("the group lifted", |s| s["strip"]["drag"]["group"] == first_tab);
    // Onto a tab of its own at the right end, inside the strip: nothing
    // to move, and the strip stays.
    pointer(&app, "move", right - 2.0, y);
    let s = app.until_settled();
    assert_eq!(scroll(&s), 0.0, "{}", s["strip"]);
    assert_eq!(s["strip"]["groups"][0]["session"], first);
    // Past the end: it scrolls until the second group comes under the
    // pointer, the dragged group goes after it, and on to the strip's end.
    pointer(&app, "move", right + 10.0, y);
    app.until("the dragged group after the second", |s| {
        s["strip"]["groups"][0]["session"] == second.as_str() && s["strip"]["groups"][1]["session"] == first
    });
    let s = app.until_settled();
    assert!(scroll(&s) > 0.0, "{}", s["strip"]);
    assert_eq!(tabs(&s)[TABS]["in_view"], true, "scrolled to the strip's end: {}", s["tabs"]);
    assert_eq!(s["strip"]["drag"]["group"], first_tab, "{}", s["strip"]);
    // Dropped: the selected tab, the group's first, is brought into view.
    assert!(!in_view(&s, &first_tab), "its first tab was left out of view: {}", s["tabs"]);
    pointer(&app, "up", right + 10.0, y);
    let s = app
        .until("the group dropped, its first tab in view", |s| s["strip"]["drag"].is_null() && in_view(s, &first_tab));
    assert_eq!(s["active_tab"], first_tab);
    assert_eq!(s["strip"]["groups"][1]["session"], first, "the group stays where it was dropped");
}
