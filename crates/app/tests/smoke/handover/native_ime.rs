use super::*;
use keyboard::code::{ENTER, ESC, H, I, N, O};

#[test]
#[ignore = "set YORI_SMOKE_MATRIX with isolated display and installed Fcitx/Mozc tools"]
fn handover_native_ime_recovers_after_review_reopen_and_focus_return() {
    if std::env::var_os("YORI_SMOKE_MATRIX").is_none() {
        return;
    }
    let _clipboard = clipboard_turn();
    let app = Smoke::for_matrix("handover_native_ime", None, true);
    let source = app.until_ready()["focus"].as_str().unwrap().to_string();
    let mut typist = Typist::new(&app);
    if std::env::var_os("YORI_SMOKE_WAYLAND").is_some() {
        typist.away_and_back(&app);
    }
    warm_up(&app, &mut typist);
    let received = app.bytes_read_then("", "", 1, || {
        for focus_return in [false, true] {
            open_review(&app, &source);
            let review_focused = |state: &Value| state["handover"]["window_focused"] == true;
            let review_x11 = typist.focus_named_window(&app, "Handover brief", review_focused);
            if focus_return {
                typist.away_and_back_for(&app, review_x11.as_deref(), review_focused);
            }
            app.key("ctrl-a");
            typist.keys(
                &["n", "i", "h", "o", "n", "n"],
                &[(&[], 0, N), (&[], 0, I), (&[], 0, H), (&[], 0, O), (&[], 0, N), (&[], 0, N)],
            );
            app.keep_shot(if focus_return { "native-composition-after-focus" } else { "native-composition" });
            typist.keys(&["Return"], &[(&[], 0, ENTER)]);
            app.until("native Japanese commit in the reviewed draft", |state| {
                state["handover"]["bytes"] == "にほん".len()
            });
            app.click("Copy reviewed brief");
            assert_eq!(clipboard_text(&app), "にほん");
            app.click("Close brief");
            app.click("Close brief");
            app.until("review window closed", |state| state["handover"].is_null());
        }
        app.type_text("x");
    });
    assert_eq!(received, b"x", "native review input never becomes source input");

    // Closing the review window mid-preedit must never wedge X11/Wayland composition
    // state on the ordinary terminal window (real non-character Escape must still arrive).
    let post_close = app.bytes_read_then("", "", 1, || {
        open_review(&app, &source);
        let review_focused = |state: &Value| state["handover"]["window_focused"] == true;
        let _ = typist.focus_named_window(&app, "Handover brief", review_focused);
        typist.keys(&["n"], &[(&[], 0, N)]);
        app.click("Close brief");
        app.until("mid-preedit review window closed", |state| state["handover"].is_null());
        typist.focus_main(&app);
        typist.keys(&["Escape"], &[(&[], 0, ESC)]);
    });
    assert_eq!(post_close, b"\x1b", "closing review mid-preedit must not leak preedit or wedge post-close keys");
}

fn warm_up(app: &Smoke, typist: &mut Typist) {
    let started = Instant::now();
    loop {
        typist.keys(&["n"], &[(&[], 0, N)]);
        if focused(&app.state()).is_some_and(|pane| pane["marked_text"].is_string()) {
            break;
        }
        assert!(started.elapsed() < WAIT, "the installed native input method never composed");
        std::thread::sleep(Duration::from_millis(200));
    }
    typist.keys(&["Escape"], &[(&[], 0, ESC)]);
    app.until("native warm-up cancelled", |state| focused(state).is_some_and(|pane| pane["marked_text"].is_null()));
    app.key("ctrl-u");
}
