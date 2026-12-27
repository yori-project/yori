//! The `strip_end` smoke check (the owner, 2026-11-12): Jump anywhere's
//! box at the tab strip's right end, shrinking to its magnifier before
//! the tabs give way; the sidebar's rows (and the rail's icons) level
//! with the panes' top; the tabs brighter; a machine never reached saying
//! "offline", never "never seen"; and one reached before the app opened,
//! by another client of this home, saying when from what this home's
//! daemon keeps: "offline · seen just now", each offline machine's name drawn
//! whole at the default and the least sidebar. On the smoke suite's own
//! framework (`smoke.rs`).

use super::*;

/// The brightest channel of any pixel in `r` (logical pixels) of a shot.
fn brightest(shot: &(u32, u32, Vec<u8>), scale: f64, r: (f64, f64, f64, f64)) -> u8 {
    let mut most = 0;
    let (mut x, mut y) = (r.0, r.1);
    while y < r.1 + r.3 {
        while x < r.0 + r.2 {
            most = most.max(*pixel(shot, scale, x, y).iter().max().unwrap());
            x += 0.5;
        }
        (x, y) = (r.0, y + 0.5);
    }
    most
}

/// What the row or card of a machine reached before the app opened says:
/// "offline · seen just now", or minutes on should the check run slowly;
/// never "offline" alone, which would mean no time was kept.
fn lately(meta: &Value) -> bool {
    meta.as_str().is_some_and(|m| {
        m == "offline · seen just now" || (m.starts_with("offline · seen ") && m.ends_with(" min ago"))
    })
}

/// Whether machine `name`'s sidebar row draws its name whole, as `state`
/// says it was drawn.
fn name_whole(s: &Value, name: &str) -> bool {
    Smoke::machine_row(s, name).is_some_and(|r| r["drawn"]["name"] == r["label"])
}

/// The Float look's one gap between the cards and the window's edges.
const EDGE: f64 = 10.0;

/// Whether two logical positions are the same, but for float noise.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

/// A shot of the window now, read back.
fn read_shot(app: &Smoke, label: &str) -> (u32, u32, Vec<u8>) {
    let path = app.shot(label).expect("a shot");
    let shot = pixels(&path);
    let _ = std::fs::remove_file(&path);
    shot
}

/// Where Jump anywhere's box is, and whether it is its magnifier alone.
fn jump(s: &Value) -> ((f64, f64, f64, f64), bool) {
    let j = &s["strip"]["jump"];
    assert!(j.is_object(), "no box in the strip: {}", s["strip"]);
    (rect(&j["rect"]), j["compact"] == true)
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn strip_end() {
    let mut app = Smoke::build("strip-end", Some("cursor_blink = false\n"), (860.0, 600.0), &[], false, false);
    // A machine this home dials that is off before the app opens: never
    // reached in this run.
    let gone = app.add_peer("old-box");
    app.peers[gone].stop();
    // Another, reached by `yori machines` (a client of this home, as an
    // earlier run of the app would be) and then off: this run never
    // reaches it either, but this home's daemon kept when it was.
    let used = app.add_peer("used-box");
    let checked = app.yori(&["machines"]);
    assert!(checked.lines().any(|l| l.starts_with("used-box\t") && l.contains("online")), "{checked}");
    app.peers[used].stop();
    app.launch();
    let launched = app.until_ready()["active_tab"].clone();
    // Two sessions of three tabs each, as the strip check's groups.
    let mut sessions = Vec::new();
    for name in ["api-server", "docs-site"] {
        std::fs::create_dir_all(app.root.join("h").join(name)).unwrap();
        let folder = Some(app.root.join("h").join(name));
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
        sessions.push(started.expect("started in time").expect("started").session.as_str().to_string());
    }
    for session in &sessions {
        let r = app.try_run("session.open", &[session]);
        assert_eq!(r["ok"], true, "{r}");
        for _ in 1..3 {
            app.run("tab.new");
        }
    }
    let s = app.state();
    let at = s["tabs"].as_array().unwrap().iter().position(|t| t["id"] == launched).unwrap();
    app.run(&format!("tab.select-{}", at + 1));
    app.run("pane.close");
    app.run("tab.select-2");
    let s = app.until("two groups of three, every pane at a prompt", |s| {
        s["tabs"].as_array().is_some_and(|t| t.len() == 6)
            && s["strip"]["groups"].as_array().is_some_and(|g| g.len() == 2)
            && shown(s).iter().all(|p| shows(p, "$"))
    });

    // The box at the strip's right end, a card one gap (10 px) in from the
    // window's edge and as tall as the strip's, with its
    // words; `+` right after the tabs, left of it; the tabs whole.
    let (width, scale) = (s["window"]["width"].as_f64().unwrap(), s["window"]["scale"].as_f64().unwrap());
    let (b, compact) = jump(&s);
    assert!(!compact, "room for its words: {}", s["strip"]);
    assert!(near(b.0 + b.2, width - EDGE), "at the strip's right end: {b:?}");
    // Its words: "⌘K" on the Mac, "Ctrl+Shift+K" elsewhere.
    assert!(b.2 > 40.0 && b.3 == 36.0, "its size kept: {b:?}");
    let full = b.2;
    let plus = rect(&yori_automation::state::button(&s, "New tab").expect("+")["rect"]);
    let tabs = s["tabs"].as_array().unwrap();
    let last = tabs.iter().map(|t| rect(&t["rect"])).fold(0.0, |m: f64, r| m.max(r.0 + r.2));
    assert!(plus.0 >= last && plus.0 + plus.2 < b.0, "+ after the tabs, the box after it: {plus:?} {b:?}");
    assert!(near(plus.1 + plus.3 / 2.0, b.1 + b.3 / 2.0), "one row: {plus:?} {b:?}");
    assert!(tabs.iter().all(|t| t["in_view"] == true), "{}", s["strip"]);
    // What the strip needs at rest (nothing hovered, nothing scrolled, the
    // labels whole): its first label's left to its last tab's right.
    assert_eq!(s["strip"]["scroll"].as_f64(), Some(0.0), "{}", s["strip"]);
    let resting = last - rect(&s["strip"]["groups"][0]["rect"]).0;
    let label = yori_automation::state::button(&s, "Jump anywhere").expect("its label")["label"].as_str().unwrap();
    assert!(label.starts_with("Jump anywhere "), "{label}");
    assert!(!yori_automation::state::labels(&s).iter().any(|l| l.starts_with("Jump anywhere") && *l != label));

    // The sidebar's rows under the logo, whose top is level with the
    // panes' cards: its 32 px mark and 12 px (no MACHINES label).
    let top = s["sidebar"]["rows_top"].as_f64().unwrap();
    let panes_top = shown(&s).iter().map(|p| rect(&p["rect"]).1).fold(f64::MAX, f64::min);
    assert_eq!(top, panes_top + 32.0 + 12.0, "under the logo, level with the panes");
    let first = &s["sidebar"]["machines"][0];
    assert_eq!(rect(&first["rect"]).1, top, "the first row at the top: {first}");

    // Brighter tabs (Yori Dark): the labels in the rows' colour (#C9CED6,
    // not #8A93A0), an icon of a tab not shown at full strength (#E6E8EB,
    // not #A3ABB6).
    app.input(json!([{"type": "pointer", "action": "move", "x": width - 4.0, "y": 590.0}]));
    let shot = read_shot(&app, "dark");
    let groups = s["strip"]["groups"].as_array().unwrap();
    let label_rect = rect(&groups[1]["rect"]);
    assert!(brightest(&shot, scale, label_rect) >= 0xB8, "the label brighter: {label_rect:?}");
    let other = tabs.iter().find(|t| t["id"] != s["active_tab"]).unwrap();
    let r = rect(&other["rect"]);
    assert!(brightest(&shot, scale, (r.0 + 10.0, r.1 + 7.0, 12.0, 12.0)) >= 0xC8, "its icon at full strength");
    app.keep_task_shot("cosmetic", "dark");

    // Old-box, never reached by any client of this home: "offline",
    // nothing more.
    let row = app.until_machine("old-box", "offline", Duration::from_secs(30));
    assert_eq!(row["meta"], "offline", "{row}");
    assert!(row["detail"].is_null(), "{row}");
    app.hover_rect(&row["rect"]);
    app.keep_task_shot("cosmetic", "offline-row");
    // Used-box, reached before the app opened: when, from this home's
    // daemon, though this run never reached it.
    let row = app.until_machine("used-box", "offline", Duration::from_secs(30));
    assert!(lately(&row["meta"]), "{row}");
    // Its name drawn whole in the 260 px sidebar, old-box's too: the
    // words give way first (client.md, "Each row").
    let s = app.state();
    for name in ["old-box", "used-box"] {
        assert!(name_whole(&s, name), "{name}'s name cut: {}", s["sidebar"]["machines"]);
    }
    assert!(row["detail"].as_str().is_some_and(|d| d.starts_with("seen ")), "{row}");
    // Hovered, its buttons and star beside it: the age in short, so its
    // name keeps its room (the owner, 2026-11-12: "offline · 2d ago").
    app.hover_rect(&row["rect"]);
    let hovered = Smoke::machine_row(&app.state(), "used-box").unwrap();
    let short = hovered["meta_short"].as_str().unwrap().to_string();
    assert!(short == "offline · now" || (short.starts_with("offline · ") && short.ends_with("m ago")), "{hovered}");
    assert!(lately(&hovered["meta"]), "at rest, the words: {hovered}");
    assert_eq!(hovered["drawn"]["name"], "used-box", "its name whole, hovered: {hovered}");
    app.keep_task_shot("machine-last-seen", "offline-seen-row-hovered");
    app.run("settings.machines");
    let s = app.until("the Machines section", |s| s["settings"]["section"] == "machines");
    let card =
        |name: &str| s["settings"]["machines"]["cards"].as_array().unwrap().iter().find(|c| c["name"] == name).cloned();
    assert_eq!(card("old-box").expect("its card")["meta"], "offline");
    assert!(lately(&card("used-box").expect("its card")["meta"]));
    app.keep_task_shot("cosmetic", "offline-card");
    // `yori machines` says the same, from the same record.
    let listed: Value = serde_json::from_str(&app.yori(&["machines", "--json", "--no-check"])).unwrap();
    let entry = |name: &str| listed.as_array().unwrap().iter().find(|m| m["name"] == name).cloned().unwrap();
    assert!(entry("used-box")["seen_ago_s"].as_u64().is_some_and(|ago| ago < 3600), "{listed}");
    assert!(entry("old-box")["seen_ago_s"].is_null(), "{listed}");
    app.run("pane.close");

    // A narrow strip (the sidebar dragged to 400 px): the box keeps its
    // words only while everything at rest fits beside it with `+`, else
    // is its magnifier alone (here, with "Ctrl+Shift+K"; the Mac's "⌘K"
    // may still fit); either way the tabs and labels stay whole.
    let s = app.until("the settings tab closed", |s| s["tabs"].as_array().is_some_and(|t| t.len() == 6));

    // The sidebar at its least, 200 px: each offline machine's name still
    // whole; what its row has no room to say, its tooltip says.
    let edge = s["window"]["sidebar"]["width"].as_f64().unwrap();
    app.input(json!([
        {"type": "pointer", "action": "down", "x": edge, "y": 300.0},
        {"type": "pointer", "action": "move", "x": 200.0, "y": 300.0},
        {"type": "pointer", "action": "up", "x": 200.0, "y": 300.0},
    ]));
    let s = app.until("the sidebar 200 px", |s| s["window"]["sidebar"]["width"].as_f64() == Some(200.0));
    for name in ["old-box", "used-box"] {
        assert!(name_whole(&s, name), "{name}'s name cut: {}", s["sidebar"]["machines"]);
    }
    let row = Smoke::machine_row(&s, "used-box").unwrap();
    if row["drawn"]["words"] == "" || row["drawn"]["words"] == "offline" {
        let tip = app.machine_label(&row["rect"]);
        assert!(tip.starts_with("offline · seen "), "its words in its tooltip: {tip}");
    }
    app.keep_task_shot("cosmetic", "offline-rows-least-sidebar");
    let edge = s["window"]["sidebar"]["width"].as_f64().unwrap();
    app.input(json!([
        {"type": "pointer", "action": "down", "x": edge, "y": 300.0},
        {"type": "pointer", "action": "move", "x": 400.0, "y": 300.0},
        {"type": "pointer", "action": "up", "x": 400.0, "y": 300.0},
    ]));
    let s = app.until("the sidebar 400 px", |s| s["window"]["sidebar"]["width"].as_f64() == Some(400.0));
    let (b, compact) = jump(&s);
    // The tabs' row: from its first label to the box's right end.
    assert_eq!(s["strip"]["scroll"].as_f64(), Some(0.0), "{}", s["strip"]);
    let strip_w = width - EDGE - rect(&s["strip"]["groups"][0]["rect"]).0;
    let fits = resting <= strip_w - full - 4.0 - 26.0 - 4.0;
    assert_eq!(compact, !fits, "{resting} px at rest in {strip_w}, the box {full} px with its words: {b:?}");
    assert!(b.2 == if fits { full } else { 26.0 } && near(b.0 + b.2, width - EDGE), "{b:?}");
    assert!(s["tabs"].as_array().unwrap().iter().all(|t| t["in_view"] == true), "{}", s["strip"]);
    // A group's words are its session's or its shown terminal's folder, so not
    // its `label`: shortened, they would end in an ellipsis.
    for g in s["strip"]["groups"].as_array().unwrap() {
        assert!(g["drawn"].as_str().is_some_and(|d| !d.is_empty() && !d.ends_with('…')), "no label shortened: {g}");
    }
    app.input(json!([{"type": "pointer", "action": "move", "x": width - 4.0, "y": 590.0}]));
    app.keep_task_shot("cosmetic", "narrow");
    // Its behaviour as before: a click opens Jump anywhere.
    app.click_rect(&s["strip"]["jump"]["rect"]);
    app.until("Jump anywhere open", |s| s["jump"].is_object());
    app.key("escape");
    app.until("closed", |s| s["jump"].is_null());

    // The rail: its machines from the panes' top too; the box stays in the strip.
    app.key(crate::SIDEBAR_TOGGLE_KEY);
    let s = app.until("the rail", |s| {
        s["sidebar"]["rail"] == true
            && s["sidebar"]["machines"].as_array().is_some_and(|m| m.iter().all(|m| m["rail_rect"].is_object()))
    });
    assert_eq!(rect(&s["sidebar"]["machines"][0]["rail_rect"]).1, top, "the rail's first icon at the top");
    let (b, compact) = jump(&s);
    assert!(!compact && near(b.0 + b.2, width - EDGE), "its words again, with the room: {b:?}");
    app.input(json!([{"type": "pointer", "action": "move", "x": width - 4.0, "y": 590.0}]));
    app.keep_task_shot("cosmetic", "rail");
    app.key(crate::SIDEBAR_TOGGLE_KEY);
    let s = app.until("the full sidebar", |s| s["sidebar"]["rail"] == false);

    // Yori Light, the sidebar at 260 px again: the same, darker for contrast.
    let edge = s["window"]["sidebar"]["width"].as_f64().unwrap();
    app.input(json!([
        {"type": "pointer", "action": "down", "x": edge, "y": 300.0},
        {"type": "pointer", "action": "move", "x": 260.0, "y": 300.0},
        {"type": "pointer", "action": "up", "x": 260.0, "y": 300.0},
    ]));
    app.until("the sidebar 260 px", |s| s["window"]["sidebar"]["width"].as_f64() == Some(260.0));
    let r = app.try_run("theme.switch", &["light"]);
    assert_eq!(r["ok"], true, "{r}");
    let s = app.until("Yori Light", |s| s["theme"]["name"] == "Yori Light");
    assert!(!jump(&s).1, "its words");
    app.input(json!([{"type": "pointer", "action": "move", "x": width - 4.0, "y": 590.0}]));
    app.keep_task_shot("cosmetic", "light");

    // A narrow window, 640 px (the least), relaunched in Yori Dark: the
    // box its magnifier alone again, the tabs whole beside it.
    let r = app.try_run("theme.switch", &["dark"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("Yori Dark", |s| s["theme"]["name"] == "Yori Dark");
    app.relaunch_with_windows(|w| w["width"] = json!(640.0));
    let s = app.until("six tabs again, 640 px wide", |s| {
        s["window"]["width"].as_f64() == Some(640.0)
            && s["tabs"].as_array().is_some_and(|t| t.len() == 6 && t.iter().all(|t| t["rect"].is_object()))
            && s["strip"]["jump"].is_object()
            && focused(s).is_some_and(|p| shows(p, "$"))
    });
    let (b, compact) = jump(&s);
    assert!(compact && near(b.0 + b.2, 640.0 - EDGE), "its magnifier alone: {b:?}");
    assert!(s["tabs"].as_array().unwrap().iter().all(|t| t["in_view"] == true), "{}", s["strip"]);
    app.input(json!([{"type": "pointer", "action": "move", "x": 636.0, "y": 590.0}]));
    app.keep_task_shot("cosmetic", "narrow-window");
}
