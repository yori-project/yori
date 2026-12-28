//! The `blocks` smoke check: what the wheel, files let go and the sidebar's
//! edge do over the window, as they did before the window's arrangement
//! became a tree of blocks (docs/designs/window-blocks.md, "Tests"):
//! recorded once and compared from then on. The app's unit tests compare
//! far more points without a window; this is the same input through a real
//! one. On the smoke suite's own framework (`smoke.rs`).

use super::*;
use std::fmt::Write as _;

const WINDOW: (f64, f64) = (960.0, 640.0);
/// Rows the wheel turns: enough to reach the end of any list here.
const FAR: i64 = 1000;
const AGENTS: usize = 12;

/// How far the machines are scrolled, and where the first agent's row is.
fn scrolled(s: &Value) -> String {
    let agents = s["sidebar"]["agents"].as_array().into_iter().flatten();
    let top = agents.filter_map(|a| a["rect"]["y"].as_f64()).fold(f64::INFINITY, f64::min);
    format!("{} {top}", s["sidebar"]["scroll"])
}

/// Down the window at `x`: what the wheel leaves scrolled there, and where
/// a file let go lands.
fn column(app: &Smoke, x: f64, file: &str) -> String {
    let mut out = String::new();
    for y in (4..WINDOW.1 as usize).step_by(28) {
        let at = |rows: i64| json!([{"type": "scroll", "x": x, "y": y, "rows": rows}]);
        app.input(at(FAR));
        let down = scrolled(&app.state());
        app.input(at(-FAR));
        // Drawn again, so what follows meets the rows where they are now.
        app.state();
        app.input(json!([{"type": "files", "action": "over", "x": x, "y": y}]));
        let over = app.state()["sidebar"]["drop"]["row"].clone();
        app.input(json!([{"type": "files", "action": "leave"}]));
        let said = if over.is_null() { let_go(app, (x, y as f64), file) } else { "into it".into() };
        writeln!(out, "{x} {y}: wheel {down} over {over} let go {said}").unwrap();
    }
    out
}

/// What the app says once a file that isn't there is let go off any row.
fn let_go(app: &Smoke, (x, y): (f64, f64), file: &str) -> String {
    app.input(json!([{"type": "files", "action": "drop", "x": x, "y": y, "paths": [file]}]));
    let s = app.until("the drop answered", |s| s["message"].is_string() || s["viewer"].is_object());
    if s["viewer"].is_object() {
        app.run("pane.close");
        app.until("the viewer closed", |s| s["viewer"].is_null());
        return "opened".into();
    }
    let said = s["message"].as_str().unwrap().to_string();
    app.key("escape");
    said
}

/// The sidebar's edge at `from`, dragged to `to`: how the sidebar is then.
fn dragged(app: &Smoke, from: f64, to: f64) -> String {
    let y = WINDOW.1 / 2.0;
    app.input(json!([
        {"type": "pointer", "action": "down", "x": from, "y": y},
        {"type": "pointer", "action": "move", "x": to, "y": y},
        {"type": "pointer", "action": "up", "x": to, "y": y},
    ]));
    let s = app.state();
    format!("rail {} width {}", s["sidebar"]["rail"], s["window"]["sidebar"]["width"])
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn blocks() {
    let (mut app, fake) = Smoke::with_stand_in("blocks", WINDOW);
    let file = app.root.join("dropped.txt");
    std::fs::write(&file, "dropped\n").unwrap();
    let file = file.to_str().unwrap();
    let mut out = String::from("no agents\n");
    out += &column(&app, 100.0, file);
    for i in 0..AGENTS {
        app.agent_in(&fake, &format!("job-{i}"), &[&format!("title Job {i}")]);
    }
    let listed = |s: &Value| s["sidebar"]["agents"].as_array().map_or(0, Vec::len);
    app.until("every agent listed", |s| listed(s) == AGENTS);
    app.until_settled();
    says_where_its_blocks_are(&app.state());
    out += "agents\n";
    for x in [4.0, 100.0, 255.0, 266.0, 700.0] {
        out += &column(&app, x, file);
    }
    for (from, to) in [(260.0, 300.0), (300.0, 190.0), (200.0, 159.0), (50.0, 161.0), (200.0, 900.0), (400.0, 20.0)] {
        writeln!(out, "edge {from} to {to}: {}", dragged(&app, from, to)).unwrap();
    }
    let sidebar = block(&app.state(), "sidebar");
    assert_eq!((&sidebar["folded"], &sidebar["slot"]["width"]), (&json!(true), &json!(50.0)), "{sidebar}");
    assert!(block(&app.state(), "agents")["slot"].is_null(), "nothing of a folded column has a slot");
    out += "the rail\n";
    for x in [4.0, 40.0, 70.0] {
        out += &column(&app, x, file);
    }
    same_as_recorded(&out);
}

/// `state`'s block `id`.
fn block(s: &Value, id: &str) -> Value {
    s["blocks"].as_array().unwrap().iter().find(|b| b["id"] == id).unwrap_or_else(|| panic!("no {id}")).clone()
}

/// `state`'s `blocks` are the window's, in the order drawn, and agree with
/// what else it says of the sidebar and the panes.
fn says_where_its_blocks_are(s: &Value) {
    let ids: Vec<&str> = s["blocks"].as_array().unwrap().iter().filter_map(|b| b["id"].as_str()).collect();
    let drawn = ["window", "sidebar", "machines", "agents", "account", "main", "tabs", "beside", "panes"];
    assert_eq!(ids, drawn);
    let window = &block(s, "window")["slot"];
    assert_eq!((window["width"].as_f64(), window["height"].as_f64()), (Some(WINDOW.0), Some(WINDOW.1)));
    assert_eq!(block(s, "sidebar")["slot"]["width"], s["window"]["sidebar"]["width"]);
    assert_eq!(block(s, "machines")["slot"]["y"], s["sidebar"]["rows_top"]);
    assert_eq!(block(s, "beside")["kind"], "row");
}

/// `text` is what was recorded; with no recording yet it becomes it, and
/// the check fails.
fn same_as_recorded(text: &str) {
    let recording = Path::new(env!("CARGO_MANIFEST_DIR")).join("golden/window-blocks/smoke.txt");
    let Ok(recorded) = std::fs::read_to_string(&recording) else {
        std::fs::write(&recording, text).unwrap();
        panic!("nothing was recorded; {} is now", recording.display());
    };
    for (was, is) in recorded.lines().zip(text.lines()) {
        assert_eq!(is, was);
    }
    assert_eq!(text.lines().count(), recorded.lines().count());
}
