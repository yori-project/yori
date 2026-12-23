//! Keep the rapid keyboard path first. Separately trace each input-method
//! response without imposing a particular spelling of intermediate marks.
use super::{Seen, Smoke, Typist, WAIT, focused, keyboard::code::*, wait_until};
use serde_json::json;
use std::time::{Duration, Instant};

pub(super) fn keyboard(app: &Smoke) -> Typist {
    let mut typist = Typist::new(app);
    if matches!(typist, Typist::Wayland { .. }) {
        // The compositor advertises the new keyboard's text input on focus.
        typist.away_and_back(app);
    }
    let marked = |s: &serde_json::Value| focused(s).is_some_and(|p| !p["marked_text"].is_null());
    let started = Instant::now();
    // The keyboard may precede Fcitx. Check the response before sending
    // another warm-up key, including a response that arrived between polls.
    while !marked(&app.state()) {
        assert!(started.elapsed() < WAIT, "fcitx5 never composed in the window");
        typist.keys(&["n"], &[(&[], 0, N)]);
        let sent = Instant::now();
        while sent.elapsed() < Duration::from_millis(200) && !marked(&app.state()) {
            std::thread::sleep(super::POLL);
        }
    }
    typist.keys(&["Escape"], &[(&[], 0, ESC)]);
    app.until("the warm-up's composition cancelled", |s| !marked(s));
    app.key("ctrl-u");
    typist
}

pub(super) fn conversion(app: &Smoke, typist: &mut Typist) {
    for cadence in [Cadence::Burst, Cadence::Checkpoints] {
        let got = app.bytes_read("", "日本".len(), || {
            let deadline = Instant::now() + WAIT;
            let mut previous = String::new();
            nihonn(
                cadence,
                |keys| {
                    let names: Vec<_> = keys.iter().map(|key| key.0).collect();
                    let taps: Vec<_> = keys.iter().map(|key| (&[][..], 0, key.1)).collect();
                    typist.keys(&names, &taps);
                },
                |count| {
                    previous = observe(app, deadline, &previous, count, cadence);
                    eprintln!("Mozc {cadence:?} after {count} keys: {previous}");
                },
            );
            typist.keys(&["space"], &[(&[], 0, SPACE)]);
            app.until("converted", |s| {
                focused(s).and_then(|p| p["marked_text"].as_str()).is_some_and(|m| m != "にほん" && !m.is_empty())
            });
            typist.keys(&["Return"], &[(&[], 0, ENTER)]);
        });
        assert_eq!(got, "日本".as_bytes(), "{cadence:?}");
    }
}

const KEYS: [(&str, u32); 6] = [("n", N), ("i", I), ("h", H), ("o", O), ("n", N), ("n", N)];

#[derive(Clone, Copy, Debug)]
enum Cadence {
    Burst,
    Checkpoints,
}

fn nihonn(cadence: Cadence, mut send: impl FnMut(&[(&str, u32)]), mut observe: impl FnMut(usize)) {
    let chunk = match cadence {
        Cadence::Burst => KEYS.len(),
        Cadence::Checkpoints => 1,
    };
    for (i, keys) in KEYS.chunks(chunk).enumerate() {
        send(keys);
        observe((i + 1) * chunk);
    }
}

fn observe(app: &Smoke, deadline: Instant, previous: &str, count: usize, cadence: Cadence) -> String {
    let what = format!("Mozc {cadence:?} preedit after {count} keys");
    let mut changes = Vec::new();
    wait_until(deadline.saturating_duration_since(Instant::now()), &what, || {
        let state = app.state();
        let pane = focused(&state).ok_or_else(|| Seen("no focused pane".into()))?;
        let mark = pane["marked_text"].as_str().unwrap_or_default();
        let advanced = if count == KEYS.len() { mark == "にほん" } else { !mark.is_empty() && mark != previous };
        if advanced {
            return Ok(mark.to_owned());
        }
        let bytes = ["k.tmp", "k.bin"]
            .into_iter()
            .find_map(|file| std::fs::metadata(app.root.join("h").join(file)).ok().map(|m| m.len()));
        let status = (state["window"]["focused"].as_bool(), pane["driving"].as_bool(), mark.chars().count(), bytes);
        if changes.len() < 32 && changes.last() != Some(&status) {
            changes.push(status);
        }
        Err(Seen(format!("window focus, driving, mark length, bytes: {changes:?}")))
    })
}

#[test]
fn matrix_never_outruns_a_delayed_composition() {
    use std::cell::RefCell;
    for cadence in [Cadence::Burst, Cadence::Checkpoints] {
        let pending = RefCell::new(String::new());
        let mut trace = Vec::new();
        nihonn(
            cadence,
            |keys| {
                assert!(pending.borrow().is_empty());
                for (name, _) in keys {
                    pending.borrow_mut().push_str(name);
                }
            },
            |_| trace.push(pending.take()),
        );
        match cadence {
            Cadence::Checkpoints => assert_eq!(trace, ["n", "i", "h", "o", "n", "n"]),
            Cadence::Burst => assert_eq!(trace, ["nihonn"]),
        }
    }
}

#[test]
#[ignore = "needs Fcitx and a private display: just app-smoke"]
fn native_composition_does_not_release_canceled_automation() {
    let app = Smoke::for_matrix("matrix-private", None, true);
    app.until_ready();
    let mut typist = keyboard(&app);
    app.run("extensions.open");
    app.input(json!([{"type":"ime","preedit":"private"}]));
    // Ordinary automation deliberately has no panel labels.
    app.key("escape");
    app.input(json!([{"type":"ime","preedit":""}]));
    conversion(&app, &mut typist);
    let got = app.bytes_read("", 3, || {
        app.input(json!([{"type":"ime","commit":"private"}]));
        app.until("local input warning", |s| s["message"].as_str().is_some_and(|m| m.starts_with("Input not sent")));
        app.key("x");
        app.until("regular typing clears the warning", |s| s["message"].is_null());
        app.input(json!([
            {"type":"ime","commit":"again"},
            {"type":"ime","preedit":"y"},
            {"type":"ime","commit":"y"},
            {"type":"ime","commit":"z"}
        ]));
    });
    assert_eq!(got, b"xyz");
}
