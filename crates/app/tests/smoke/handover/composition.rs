use super::*;

#[test]
#[ignore = "needs a display server and checked handover daemon"]
fn closed_or_replaced_review_discards_late_ime_commit() {
    let _clipboard = clipboard_turn();
    for reopen in [false, true] {
        let app = Smoke::new(if reopen { "handover_ime_reopen" } else { "handover_ime_close" });
        let source = app.until_ready()["focus"].as_str().unwrap().to_string();
        let received = app.bytes_read_then("", "", 1, || {
            open(&app, &source);
            let old_review_id = app.state()["handover"]["review_id"].as_u64().unwrap();
            app.click("Copy reviewed brief");
            let original = clipboard_text(&app);
            app.input(json!([{"type":"ime", "target":"handover", "preedit":"private pending composition"}]));
            app.key("enter");
            app.key("escape");
            assert!(app.state()["handover"].is_object(), "composition Escape must not close review");
            app.click("Copy reviewed brief");
            assert_eq!(clipboard_text(&app), original, "composition Enter must not insert a newline");
            click_with_queued_composition(&app, "Close brief");
            if reopen {
                open(&app, &source);
                let new_review_id = app.state()["handover"]["review_id"].as_u64().unwrap();
                assert_ne!(new_review_id, old_review_id);
                // A late commit addressed to the retired review must never enter the new review.
                app.input(json!([
                    {"type":"ime", "target":"handover", "review_id": old_review_id, "commit":"stale-old-commit"}
                ]));
                app.click("Copy reviewed brief");
                assert_eq!(clipboard_text(&app), original, "a replacement draft cannot receive the old commit");
                app.type_text("deliberate new edit");
                app.click("Copy reviewed brief");
                assert!(clipboard_text(&app).contains("deliberate new edit"));
                app.click("Close brief");
                app.click("Close brief");
            }
            app.type_text("x");
        });
        assert_eq!(received, b"x", "the late editor commit must never become source input");
    }
}

pub(super) fn click_with_queued_composition(app: &Smoke, label: &str) {
    let review_id = app.state()["handover"]["review_id"].as_u64().unwrap();
    queued_ime_click(
        app,
        label,
        vec![
            json!({"type":"ime", "target":"handover", "review_id": review_id, "preedit":"private pending update"}),
            json!({"type":"ime", "target":"handover", "review_id": review_id, "commit":"private pending composition"}),
        ],
    );
}

pub(super) fn click_with_queued_direct_commit(app: &Smoke, label: &str) {
    let review_id = app.state()["handover"]["review_id"].as_u64().unwrap();
    queued_ime_click(
        app,
        label,
        vec![json!({"type":"ime", "target":"handover", "review_id": review_id, "commit":"private-direct-commit"})],
    );
}

fn queued_ime_click(app: &Smoke, label: &str, queued: Vec<Value>) {
    let state = app.state();
    let button = state["buttons"].as_array().unwrap().iter().find(|button| button["label"] == label).unwrap();
    let (left, top, width, height) = rect(&button["rect"]);
    let mut events =
        vec![json!({"type":"pointer", "target":"handover", "action":"click", "x":left+width/2.0, "y":top+height/2.0})];
    events.extend(queued);
    app.input(Value::Array(events));
}

#[test]
#[ignore = "needs a display server and checked handover daemon"]
fn handover_focus_round_trip_discards_pending_composition() {
    let _clipboard = clipboard_turn();
    let app = Smoke::new("handover_ime_focus");
    let source = app.until_ready()["focus"].as_str().unwrap().to_string();
    let received = app.bytes_read_then("", "", 1, || {
        open(&app, &source);
        app.click("Copy reviewed brief");
        let original = clipboard_text(&app);
        app.input(json!([
            {"type":"ime", "target":"handover", "preedit":"private composition"},
            {"type":"focus", "target":"handover", "focused":false},
            {"type":"focus", "target":"handover", "focused":true},
        ]));
        app.click("Copy reviewed brief");
        assert_eq!(clipboard_text(&app), original);
        app.click("Close brief");
        app.type_text("x");
    });
    assert_eq!(received, b"x");
}

#[test]
#[ignore = "needs a display server and checked handover daemon"]
fn closed_review_discards_direct_ime_commit_without_preedit() {
    let app = Smoke::new("handover_ime_direct_commit");
    let source = app.until_ready()["focus"].as_str().unwrap().to_string();
    let received = app.bytes_read_then("", "", 1, || {
        open(&app, &source);
        click_with_queued_direct_commit(&app, "Close brief");
        app.input(json!([{"type":"ime", "target":"ordinary", "commit":"x"}]));
    });
    assert_eq!(received, b"x");
}
