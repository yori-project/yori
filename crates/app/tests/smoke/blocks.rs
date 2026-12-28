//! The `blocks` smoke check: what the wheel, files let go and the sidebar's
//! edge do over the window's blocks (docs/designs/window-blocks.md), through
//! a real window. The app's unit tests try far more places without one. On
//! the smoke suite's own framework (`smoke.rs`).

use super::*;

const WINDOW: (f64, f64) = (960.0, 640.0);
/// Rows the wheel turns: enough to reach the end of any list here.
const FAR: i64 = 1000;
const AGENTS: usize = 12;
/// Between the places tried down the window.
const STEP: usize = 28;
/// On this machine's row, one of the places tried.
const MACHINE_ROW: (f64, f64) = (100.0, 116.0);
/// Said of files let go over the sidebar, but off every row.
const OFF_EVERY_ROW: &str = "drop it on a folder, a pin or a machine";

/// The sidebar's lists.
#[derive(Debug, PartialEq)]
enum List {
    Machines,
    Agents,
}

/// What happens to files let go.
#[derive(Debug, PartialEq)]
enum LetGo {
    /// Copied into the row of this kind under them.
    Into(String),
    /// Refused, in these words.
    Refused(String),
    /// Opened in the window.
    Opened,
}

/// The places tried down the window at `x`.
fn places_down(x: f64) -> impl Iterator<Item = (f64, f64)> {
    (4..WINDOW.1 as usize).step_by(STEP).map(move |y| (x, y as f64))
}

/// How far the machines are scrolled, and where the first agent's row is.
fn scrolled(s: &Value) -> (f64, f64) {
    let agents = s["sidebar"]["agents"].as_array().into_iter().flatten();
    let top = agents.filter_map(|a| a["rect"]["y"].as_f64()).fold(f64::INFINITY, f64::min);
    (s["sidebar"]["scroll"].as_f64().unwrap(), top)
}

/// The list the wheel scrolls at `(x, y)`, scrolled back after.
fn scrolls(app: &Smoke, (x, y): (f64, f64)) -> Option<List> {
    let turn = |rows: i64| app.input(json!([{"type": "scroll", "x": x, "y": y, "rows": rows}]));
    let before = scrolled(&app.state());
    turn(FAR);
    let after = scrolled(&app.state());
    turn(-FAR);
    assert_eq!(scrolled(&app.state()), before, "scrolled back at {x}, {y}");
    match (after.0 != before.0, after.1 != before.1) {
        (false, false) => None,
        (true, false) => Some(List::Machines),
        (false, true) => Some(List::Agents),
        (true, true) => panic!("both lists scrolled at {x}, {y}: {before:?} to {after:?}"),
    }
}

/// What the app does with `file`, which isn't there, let go at `(x, y)`: off
/// any row it is really let go.
fn let_go(app: &Smoke, (x, y): (f64, f64), file: &str) -> LetGo {
    app.input(json!([{"type": "files", "action": "over", "x": x, "y": y}]));
    let over = app.state()["sidebar"]["drop"]["row"].as_str().map(str::to_string);
    app.input(json!([{"type": "files", "action": "leave"}]));
    if let Some(row) = over {
        return LetGo::Into(row);
    }
    app.input(json!([{"type": "files", "action": "drop", "x": x, "y": y, "paths": [file]}]));
    let s = app.until("the drop answered", |s| s["message"].is_string() || s["viewer"].is_object());
    if s["viewer"].is_object() {
        app.run("pane.close");
        app.until("the viewer closed", |s| s["viewer"].is_null());
        return LetGo::Opened;
    }
    app.key("escape");
    LetGo::Refused(s["message"].as_str().unwrap().to_string())
}

/// Down the open sidebar at `x`, files let go land on the machine's row or
/// are refused.
fn sidebar_takes_files(app: &Smoke, x: f64, file: &str) {
    for at in places_down(x) {
        let expected = match at {
            MACHINE_ROW => LetGo::Into("machine".into()),
            _ => LetGo::Refused(OFF_EVERY_ROW.into()),
        };
        assert_eq!(let_go(app, at, file), expected, "at {at:?}");
    }
}

/// Down the window at `x`, off the open sidebar: the wheel scrolls neither
/// of its lists, and files let go open.
fn nothing_of_the_sidebars(app: &Smoke, x: f64, file: &str) {
    for at in places_down(x) {
        assert_eq!((scrolls(app, at), let_go(app, at, file)), (None, LetGo::Opened), "at {at:?}");
    }
}

/// The sidebar's edge at `from`, dragged to `to`: how wide the sidebar is
/// then, none for the rail.
fn dragged(app: &Smoke, from: f64, to: f64) -> Option<f64> {
    let y = WINDOW.1 / 2.0;
    app.input(json!([
        {"type": "pointer", "action": "down", "x": from, "y": y},
        {"type": "pointer", "action": "move", "x": to, "y": y},
        {"type": "pointer", "action": "up", "x": to, "y": y},
    ]));
    let s = app.state();
    let width = s["window"]["sidebar"]["width"].as_f64();
    assert_eq!(s["sidebar"]["rail"], width.is_none(), "{}", s["window"]["sidebar"]);
    width
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn blocks() {
    let (mut app, fake) = Smoke::with_stand_in("blocks", WINDOW);
    let file = app.root.join("dropped.txt");
    std::fs::write(&file, "dropped\n").unwrap();
    let file = file.to_str().unwrap();
    // With no agents, and all the machines in view, nothing scrolls.
    assert!(places_down(100.0).all(|at| scrolls(&app, at).is_none()));
    sidebar_takes_files(&app, 100.0, file);
    for i in 0..AGENTS {
        app.agent_in(&fake, &format!("job-{i}"), &[&format!("title Job {i}")]);
    }
    let listed = |s: &Value| s["sidebar"]["agents"].as_array().map_or(0, Vec::len);
    app.until("every agent listed", |s| listed(s) == AGENTS);
    app.until_settled();
    says_where_its_blocks_are(&app.state());

    // The agents' from their slot down, the account under them too.
    let agents_from = block(&app.state(), "agents")["slot"]["y"].as_f64().unwrap();
    for x in [4.0, 100.0, 255.0] {
        for at in places_down(x) {
            let list = if at.1 < agents_from { List::Machines } else { List::Agents };
            assert_eq!(scrolls(&app, at), Some(list), "at {at:?}, the agents from {agents_from}");
        }
        sidebar_takes_files(&app, x, file);
    }
    for x in [266.0, 700.0] {
        nothing_of_the_sidebars(&app, x, file);
    }

    for (from, to, width) in [
        (260.0, 300.0, Some(300.0)),
        (300.0, 190.0, Some(200.0)),
        (200.0, 159.0, None),
        (50.0, 161.0, Some(200.0)),
        (200.0, 900.0, Some(400.0)),
        (400.0, 20.0, None),
    ] {
        assert_eq!(dragged(&app, from, to), width, "from {from} to {to}");
    }
    let sidebar = block(&app.state(), "sidebar");
    assert_eq!((&sidebar["folded"], &sidebar["slot"]["width"]), (&json!(true), &json!(50.0)), "{sidebar}");
    assert!(block(&app.state(), "agents")["slot"].is_null(), "nothing of a folded column has a slot");
    for x in [4.0, 40.0, 70.0] {
        nothing_of_the_sidebars(&app, x, file);
    }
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
