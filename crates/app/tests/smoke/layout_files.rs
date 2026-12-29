//! The `layout_files` smoke check: a person's own layout, picked, edited as
//! the app runs, broken, mended, got out of and there again at the next
//! launch (docs/designs/layout-files.md), through a real window. On the
//! smoke suite's own framework (`smoke.rs`).

use super::*;

/// Panes on the left over the tab strip, the lists on the right.
const WORK: &str = r#"{
  "format": 1,
  "root": {
    "type": "row",
    "children": [
      { "type": "column", "children": [{ "type": "panes" }, { "type": "tabs" }] },
      {
        "type": "column", "id": "right", "size": 240, "drag-edge": "left", "padding": 8,
        "children": [{ "type": "machines", "padding": { "top": 8 } }, { "type": "agents" }, { "type": "account" }]
      }
    ]
  }
}
"#;

/// Lists alone.
const LISTS: &str = r#"{ "format": 1, "root": { "type": "row", "children": [
  { "type": "machines", "size": "rest" }, { "type": "agents", "size": "rest" }
] } }"#;

fn block(s: &Value, id: &str) -> Option<Value> {
    s["blocks"].as_array().unwrap().iter().find(|b| b["id"] == id).cloned()
}

fn width_of(s: &Value, id: &str) -> Option<f64> {
    block(s, id).and_then(|b| b["slot"]["width"].as_f64())
}

fn shows_layout(s: &Value, name: &str) -> bool {
    s["window"]["layout"]["showing"] == name
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_files() {
    let mut app = Smoke::new("layout-files");
    let s = app.until_ready();
    let machine = app.local_name();
    let terminal = focused(&s).unwrap()["terminal"].clone();
    let folder = app.config.join("layouts/work");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("layout.json");
    std::fs::write(&file, WORK).unwrap();
    let listed =
        |s: &Value| s["window"]["layout"]["names"].as_array().is_some_and(|names| names.contains(&json!("work")));
    app.until("the layout found", listed);

    // Picked, its blocks are where it says, and the terminal is the same one.
    assert_eq!(app.try_run("layout.switch", &["work"])["ok"], true);
    let s = app.until("the layout shown", |s| shows_layout(s, "work") && width_of(s, "right").is_some());
    let (panes, tabs, right) = (block(&s, "panes"), block(&s, "tabs"), block(&s, "right"));
    let at = |b: &Option<Value>, side: &str| b.as_ref().unwrap()["slot"][side].as_f64().unwrap();
    assert!(at(&panes, "x") < at(&right, "x") && at(&panes, "y") < at(&tabs, "y"), "{}", s["blocks"]);
    app.type_text("echo in-$((40 + 2))\n");
    let s = app.until("typing still works", |s| focused(s).is_some_and(|p| shows(p, "in-42")));
    assert_eq!(focused(&s).unwrap()["terminal"], terminal);
    app.keep_shot("work");

    // Saved again, it applies at once.
    let before = width_of(&s, "right").unwrap();
    std::fs::write(&file, WORK.replace("240", "300")).unwrap();
    app.until("the edit applied", |s| width_of(s, "right") == Some(before + 60.0));

    // Broken, it changes nothing and says where.
    std::fs::write(&file, WORK.replace("240", "\"big\"")).unwrap();
    let s = app.until("the mistake said", |s| s["window"]["layout"]["card"].is_object());
    assert_eq!(width_of(&s, "right"), Some(before + 60.0));
    let card = &s["window"]["layout"]["card"];
    assert!(card["sentence"].as_str().unwrap().contains("`size` of `right`"), "{card}");
    app.keep_shot("mistake");
    app.click("Copy for agent");
    let copied = clipboard_text(&app);
    let (said, fenced) = copied.split_once("```").unwrap();
    assert!(said.contains("layout.json") && !said.contains("work"), "{copied}");
    assert!(fenced.contains("folder: work") && fenced.contains("\"size\": \"big\""), "{copied}");
    app.key("escape");
    app.until("the card closed", |s| s["window"]["layout"]["card"].is_null());
    std::fs::write(&file, WORK).unwrap();
    app.until("mended", |s| width_of(s, "right") == Some(before));

    // There again at the next launch.
    app.quit();
    app.launch();
    app.until("the layout back", |s| shows_layout(s, "work") && width_of(s, "right") == Some(before));

    // With nowhere to show a terminal, none is started, and the card says so.
    app.until_ready();
    std::fs::write(&file, LISTS).unwrap();
    app.until("the panes gone", |s| block(s, "panes").is_none());
    let terminals = |s: &Value| s["sessions"].to_string().matches("\"command\"").count();
    let running = terminals(&app.state());
    assert_eq!(app.try_run("file.open", &[&machine, "private.txt"])["ok"], false);
    app.until("the file card", |s| s["window"]["layout"]["card"].is_object());
    app.click("Copy for agent");
    let copied = clipboard_text(&app);
    assert!(copied.contains("Block needed: panes") && copied.contains("layout.json"), "{copied}");
    assert!(
        copied.contains("folder: work") && !copied.contains("private.txt") && !copied.contains("in-42"),
        "{copied}"
    );
    app.key("escape");
    app.until("the file card closed", |s| s["window"]["layout"]["card"].is_null());
    assert_eq!(app.try_run("tab.new", &[])["ok"], false);
    let s = app.until("the card", |s| s["window"]["layout"]["card"].is_object());
    assert!(s["window"]["layout"]["card"]["sentence"].as_str().unwrap().contains("`panes`"));
    app.keep_shot("no-panes");
    assert_eq!(terminals(&app.until_settled()), running);

    // The reset key works from under what has the keyboard.
    app.run("jump");
    app.type_text("sw");
    app.input(json!([{"type": "key", "key": "ctrl-alt-shift-escape"}]));
    let s = app.until("Yori's own layout", |s| shows_layout(s, "yori") && block(s, "sidebar").is_some());
    assert_eq!(s["jump"]["query"], "sw", "what was open stays: {}", s["jump"]);
    assert_eq!(focused(&s).unwrap()["terminal"], terminal);
}

/// A second copy of the active tab can be picked, then given a new tab.
/// Turning away from the active copy must leave the other one without keys.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn panes_in_a_stack() {
    let app = Smoke::new("panes-in-a-stack");
    let ready = app.until_ready();
    let first = focused(&ready).unwrap()["terminal"].clone();
    let folder = app.config.join("layouts/together");
    std::fs::create_dir_all(&folder).unwrap();
    let layout = r#"{"format":1,"root":{"type":"column","children":[
      {"type":"tabs"},{"type":"row","children":[
        {"type":"panes","id":"left"},
        {"type":"stack","switcher":"bottom","children":[
            {"type":"panes","id":"right"},{"type":"agents","id":"list"}
        ]}
      ]}
    ]}}"#;
    std::fs::write(folder.join("layout.json"), layout).unwrap();
    app.until("layout found", |s| {
        s["window"]["layout"]["names"].as_array().is_some_and(|names| names.contains(&json!("together")))
    });
    assert_eq!(app.try_run("layout.switch", &["together"])["ok"], true);
    let state = app.until("both copies", |s| width_of(s, "right").is_some());
    app.click_rect(&block(&state, "right").unwrap()["content"]);
    app.until("second copy selected", |s| block(s, "right").is_some_and(|b| b["keyboard"] == true));
    app.key("cmd-t");
    let s = app.until("two different tabs at their prompts", |s| {
        shown(s).len() == 2 && shown(s).iter().all(|p| p["state"] == "running" && shows(p, "$"))
    });
    let second = focused(&s).unwrap()["terminal"].clone();
    assert_ne!(first, second);
    app.type_text("echo second-$((6*7))\n");
    app.until("typing in the new tab", |s| focused(s).is_some_and(|p| shows(p, "second-42")));
    assert_eq!(app.try_run("stack.turn", &["list"])["ok"], true);
    app.until("no hidden keyboard", |s| width_of(s, "list").is_some() && focused(s).is_none());
    assert_eq!(app.try_run("stack.turn", &["right"])["ok"], true);
    let s = app.until("second tab back", |s| focused(s).is_some_and(|p| p["terminal"] == second));
    app.click_rect(&s["tabs"][0]["rect"]);
    app.until("strip focuses the left block", |s| {
        shown(s).len() == 2 && focused(s).is_some_and(|p| p["terminal"] == first)
    });
}
