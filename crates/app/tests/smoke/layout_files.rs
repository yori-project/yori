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

/// A new tab goes to the empty group that was clicked. Hiding it leaves no keyboard.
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
    let state = app.until("empty second group", |s| width_of(s, "right").is_some());
    assert_eq!(shown(&state).len(), 1);
    let (x, y, _, _) = rect(&block(&state, "right").unwrap()["content"]);
    app.input(json!([{"type":"pointer","action":"click","x":x+20.0,"y":y+20.0}]));
    app.until("empty group focused", |s| block(s, "right").is_some_and(|b| b["keyboard"] == true));
    app.click_rect(&block(&state, "right").unwrap()["content"]);
    app.until("open tab offered", |s| s["new_tab_menu"]["rows"][0]["says"] == "Shown");
    app.key("escape");
    app.until("inline menu closed", |s| s["new_tab_menu"].is_null());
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

/// An opaque sky leaves a known colour under the upper cells. The lower
/// part exercises scaling, antialiasing and compositing across pane edges.
fn landscape(sky: &str, ridge: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="800">
 <rect width="1200" height="800" fill="{sky}"/>
 <circle cx="890" cy="300" r="112" fill="#ffddaa"/>
 <path d="M0 610 Q180 320 480 510 T1200 420 V800 H0Z" fill="{ridge}"/>
 <path d="M0 580 Q230 740 540 575 T1200 660 V800 H0Z" fill="#284773"/>
 <path d="M0 700 Q280 535 620 720 T1200 690 V800 H0Z" fill="#122948"/>
 </svg>"##
    )
}

fn sky_under_cell(app: &Smoke, sky: &str) {
    let shot = pixels(&app.shot("sky").unwrap());
    let s = app.state();
    let pane = rgb(s["theme"]["ui"]["pane"].as_str().unwrap());
    let expected = std::array::from_fn::<_, 3, _>(|i| ((pane[i] as u16 + rgb(sky)[i] as u16) / 2) as u8);
    let seen = cell_colour(&shot, &s, focused(&s).unwrap(), 8, 7);
    assert!(seen.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1), "{seen:?} vs {expected:?}");
    assert_eq!(pixel(&shot, 1.0, 1.0, 1.0), rgb(sky));
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_picture() {
    let app = Smoke::with_settings("picture", Some("theme = \"dark\"\ncursor_blink = false\n"), (1200., 800.), &[]);
    app.until_ready();
    app.input(json!([{"type":"appearance","dark":true}]));
    let folder = app.config.join("layouts/hills");
    let images = folder.join("images");
    std::fs::create_dir_all(&images).unwrap();
    std::fs::write(images.join("day.svg"), landscape("#8FCDE6", "#74BBA9")).unwrap();
    std::fs::write(images.join("night.svg"), landscape("#342959", "#705490")).unwrap();
    let layout = json!({"format":1,"root":{"type":"panes","padding":20,"look":{
    "theme":"system",
    "colors":{"look.background":{"dark":"#101620","light":"#FFFDF7"},"ui.pane":{"dark":"#201735","light":"#FFF6E6"}},
    "background":[{"gradient":"linear","angle":90,"stops":[{"color":"ui.accent"},{"color":"none"}]},
    {"dark":{"image":"images/night.svg"},"light":{"image":"images/day.svg"}},
    {"gradient":"radial","from":[0.5,1],"radius":0.3,"stops":[{"color":"#FF00AA55"},{"color":"none"}]}],
    "each-pane":{"background":{"color":"ui.pane","opacity":0.5},"program-background":1}
    }}});
    std::fs::write(folder.join("layout.json"), layout.to_string()).unwrap();
    app.until("the folder listed", |s| s["window"]["layout"]["names"].to_string().contains("hills"));
    assert_eq!(app.try_run("layout.switch", &["hills"])["ok"], true);
    app.until("the picture layout", |s| shows_layout(s, "hills"));
    app.run("pane.split-right");
    app.until("the second terminal has its layout colours", |s| {
        focused(s).is_some_and(|p| p["drawn"]["colors"]["background"] == "#101620")
    });
    sky_under_cell(&app, "#342959");
    app.keep_task_shot("look", "dark");
    app.input(json!([{"type":"appearance","dark":false}]));
    app.until("system layout over fixed personal dark", |s| {
        s["theme"]["scheme"] == "light" && s["theme"]["choice"] == "dark"
    });
    app.until("the terminal changes colour", |s| {
        focused(s).is_some_and(|p| p["drawn"]["colors"]["background"] == "#FFFDF7")
    });
    sky_under_cell(&app, "#8FCDE6");
    app.keep_task_shot("look", "light");
    reload_picture(&app, &images);
    app.type_text("printf '\\033]11;#123456\\007'\n");
    let s =
        app.until("program colour", |s| focused(s).is_some_and(|p| p["drawn"]["colors"]["background"] == "#123456"));
    let shot = pixels(&app.shot("program").unwrap());
    assert_eq!(cell_colour(&shot, &s, focused(&s).unwrap(), 8, 7), rgb("#123456"));
    let mut softer = layout;
    softer["root"]["look"]["each-pane"]["program-background"] = json!(0.6);
    softer["root"]["look"]["colors"]["ui.pane"] = json!("#FFF6E8");
    std::fs::write(folder.join("layout.json"), softer.to_string()).unwrap();
    app.until("the edited look", |s| s["theme"]["ui"]["pane"] == "#FFF6E8");
    let shot = pixels(&app.shot("softer").unwrap());
    let seen = cell_colour(&shot, &s, focused(&s).unwrap(), 8, 7);
    let expected = std::array::from_fn::<_, 3, _>(|i| {
        ((2 * (u16::from(rgb("#F0C090")[i]) + u16::from(rgb("#FFF6E8")[i])) + 6 * u16::from(rgb("#123456")[i])) / 10)
            as u8
    });
    assert!(seen.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2), "{seen:?} vs {expected:?}");
    app.run("layout.reset");
    app.until("the person's theme", |s| s["theme"]["ui"]["pane"] != "#FFF6E8");
}

fn reload_picture(app: &Smoke, images: &std::path::Path) {
    let before = app.until("a picture presented", |s| s["window"]["pictures"]["visible"].as_u64().unwrap() > 0);
    let counts = &before["window"]["pictures"];
    app.input(json!([{"type":"window","action":"recover-on-upload"}]));
    std::fs::write(images.join("day.svg"), landscape("#F0C090", "#D87777")).unwrap();
    app.until("reading the saved picture", |s| s["window"]["pictures"]["waiting"] == true);
    app.input(json!([{"type":"window","action":"resize","width":1180,"height":780}]));
    let after = app.until("the recovered surface presents the replacement", |s| {
        let frames = &s["window"]["pictures"];
        frames["recover_on_upload"] == false
            && frames["waiting"] == false
            && frames["visible"].as_u64() > counts["visible"].as_u64()
    });
    let frames = &after["window"]["pictures"];
    assert!(frames["pending"].as_u64() > counts["pending"].as_u64(), "{frames}");
    assert_eq!(frames["missing"], counts["missing"], "{counts} -> {frames}");
    sky_under_cell(app, "#F0C090");
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_views_look() {
    let placed = |s: &Value| VIEW_BLOCKS.iter().all(|id| width_of(s, id).is_some());
    let app =
        Smoke::with_settings("layout-views", Some("theme = \"dark\"\ncursor_blink = false\n"), (1200., 800.), &[]);
    let ready = app.until_ready();
    let terminal = focused(&ready).unwrap()["terminal"].clone();
    let folder = app.config.join("layouts/views");
    std::fs::create_dir_all(&folder).unwrap();
    let layout = json!({"format":1,"root":{"type":"row","children":[
        {"type":"panes","id":"left"},{"type":"panes","id":"right"},
        {"type":"terminal","shows":"chosen","id":"pin"}
    ],"look":{"theme":"light","background":"#204060","each-pane":{
        "background":{"color":"#80A0C0","opacity":0.5},"program-background":0.5
    }}}});
    std::fs::write(folder.join("layout.json"), layout.to_string()).unwrap();
    app.until("layout found", |s| s["window"]["layout"]["names"].to_string().contains("views"));
    assert_eq!(app.try_run("layout.switch", &["views"])["ok"], true);
    let state = app.until("three places", placed);
    app.click_rect(&block(&state, "right").unwrap()["content"]);
    app.until("the tab on the left is offered", |s| s["new_tab_menu"]["rows"][0]["says"] == "Shown");
    app.key("enter");
    app.until("tab picked on the right", |s| {
        s["new_tab_menu"].is_null() && block(s, "right").is_some_and(|b| b["keyboard"] == true)
    });
    app.click_rect(&block(&state, "pin").unwrap()["content"]);
    app.until("the running terminal and search", |s| s["new_tab_menu"]["rows"][1]["name"] == "Jump anywhere");
    app.key("enter");
    let state = app.until("the same terminal chosen", |s| {
        focused(s).is_some_and(|p| p["tab"].is_null() && p["terminal"] == terminal)
    });
    check_backgrounds(&app, &state, "pane", "#507090");
    app.type_text("printf '\\033]11;#103050\\007'\n");
    let state = app
        .until("program background", |s| focused(s).is_some_and(|p| p["drawn"]["colors"]["background"] == "#103050"));
    check_backgrounds(&app, &state, "program", "#305070");
    for name in ["focus", "agents", "yori"] {
        assert_eq!(app.try_run("layout.switch", &[name])["ok"], true);
        app.until("the personal theme", |s| shows_layout(s, name) && s["theme"]["scheme"] == "dark");
    }
    assert_eq!(app.try_run("layout.switch", &["views"])["ok"], true);
    // The theme follows the selection. Block positions follow the presented frame.
    let state = app.until("the layout theme and its three places", |s| {
        shows_layout(s, "views") && s["theme"]["scheme"] == "light" && placed(s)
    });
    check_backgrounds(&app, &state, "restored", "#305070");
    app.run("layout.reset");
    app.until("the default layout and theme", |s| {
        shows_layout(s, "yori") && block(s, "sidebar").is_some() && s["theme"]["scheme"] == "dark"
    });
}

const VIEW_BLOCKS: [&str; 3] = ["left", "right", "pin"];

fn check_backgrounds(app: &Smoke, state: &Value, shot: &str, colour: &str) {
    let shot = pixels(&app.shot(shot).unwrap());
    for id in VIEW_BLOCKS {
        let (x, y, w, h) = rect(&block(state, id).unwrap()["content"]);
        let seen = pixel(&shot, 1.0, x + w / 2., y + h / 2.);
        assert!(seen.iter().zip(rgb(colour)).all(|(a, b)| a.abs_diff(b) <= 2), "{id}: {seen:?} vs {colour}");
    }
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_font_cells() {
    let app = Smoke::with_settings("font-cells", None, (1200., 800.), &[]);
    app.until_ready();
    let folder = app.config.join("layouts/two");
    std::fs::create_dir_all(&folder).unwrap();
    let layout = json!({"format":1,"root":{"type":"column","children":[{"type":"tabs"},
        {"type":"row","look":{"terminal-font":{"line-height":1.5}},"children":[
        {"type":"panes","id":"small","look":{"terminal-font":{"size":10}}},
        {"type":"terminal","id":"big","shows":"chosen","look":{"terminal-font":{"size":20,"family":"IBM Plex Mono"}}}
    ]}]}});
    std::fs::write(folder.join("layout.json"), layout.to_string()).unwrap();
    app.until("two fonts available", |s| s["window"]["layout"]["names"].to_string().contains("two"));
    assert_eq!(app.try_run("layout.switch", &["two"])["ok"], true);
    let state = app.until("two views", |s| width_of(s, "big").is_some());
    check_pointer_cells(&app, 6., 15.);
    app.click_rect(&block(&state, "big").unwrap()["content"]);
    app.until("choose the running terminal", |s| s["new_tab_menu"]["rows"][1]["name"] == "Jump anywhere");
    app.key("enter");
    app.until("chosen copy", |s| focused(s).is_some_and(|p| p["tab"].is_null()));
    check_pointer_cells(&app, 12., 30.);
}

fn check_pointer_cells(app: &Smoke, width: f64, height: f64) {
    app.type_text("printf '\\033[2J\\033[Halpha beta gamma\\n'\n");
    let state = app.until("line at top", |s| {
        focused(s).is_some_and(|p| screen_rows(p).first().is_some_and(|r| r == "alpha beta gamma"))
    });
    let (left, top, ..) = rect(&focused(&state).unwrap()["terminal_rect"]);
    let (x, y) = (left + 5.5 * width, top + 3.5 * height);
    let expected = b"\x1b[<0;6;4M\x1b[<0;6;4m\x1b[<64;6;4M";
    let got = app.bytes_read("\\033[?1000h\\033[?1006h", expected.len(), || {
        app.until("mouse reports", |s| focused(s).is_some_and(|p| p["mouse_tracking"] == true));
        app.input(json!([
            {"type":"pointer","action":"click","x":x,"y":y},
            {"type":"scroll","x":x,"y":y,"rows":-1}
        ]));
    });
    assert_eq!(got, expected);
    let y = top + height / 2.;
    app.input(json!([
        {"type":"pointer","action":"down","x":left+width/2.,"y":y},
        {"type":"pointer","action":"move","x":left+width*9.5,"y":y},
        {"type":"pointer","action":"up","x":left+width*9.5,"y":y}
    ]));
    app.until("first ten cells selected", |s| focused(s).is_some_and(|p| p["selection"] == "alpha beta"));
    app.input(json!([{"type":"pointer","action":"click","x":x,"y":y}]));
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_window_survives_compositor_changes() {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt;
    if std::env::var_os("YORI_SMOKE_WAYLAND").is_some() {
        return wayland_window();
    }
    let app = Smoke::on_own_x11("layout-window");
    let before = app.until_ready();
    let terminal = focused(&before).unwrap()["terminal"].clone();
    let (_, display) = app.own_x.as_ref().unwrap();
    let (conn, screen) = x11rb::connect(Some(display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let selection = conn.intern_atom(false, format!("_NET_WM_CM_S{screen}").as_bytes()).unwrap().reply().unwrap().atom;
    let native = || app.on_x("xdotool", &["search", "--sync", "--onlyvisible", "--class", "yori"]);
    let original = native();
    app.on_x("xdotool", &["windowfocus", "--sync", &original]);
    app.until("the window has the keyboard", |s| s["window"]["focused"] == true);
    app.type_text("echo preserved-$((40");
    app.until("half typed", |s| focused(s).is_some_and(|p| shows(p, "$ echo preserved-")));
    let state = choose_clear_window(&app);
    assert_eq!(state["window"]["requested"]["behind"], "see-through");
    assert_eq!(state["window"]["granted"]["behind"], "solid");
    assert_eq!(state["window"]["reason"], "no-compositor");

    // Stand in for the compositor's selection on this check's private Xvfb.
    let replaced = |window: &str| {
        wait_until(WAIT, "native focus transferred", || {
            let focus = conn.get_input_focus().unwrap().reply().unwrap().focus;
            if focus != root && focus > 1 && focus.to_string() != window { Ok(focus.to_string()) } else { Err(focus) }
        })
    };
    let change = |owner, window: &str, expected: &str| {
        conn.set_selection_owner(owner, selection, x11rb::CURRENT_TIME).unwrap().check().unwrap();
        app.on_x("xdotool", &["windowfocus", "--sync", &root.to_string()]);
        app.until("focus left", |s| s["window"]["focused"] == false);
        app.on_x("xdotool", &["windowfocus", "--sync", window]);
        let state = app.until("replacement focused", |s| {
            s["window"]["focused"] == true && s["window"]["granted"]["behind"] == expected
        });
        assert_eq!(state["window"]["granted"]["title-bar"], "hidden");
        assert_eq!(focused(&state).unwrap()["terminal"], terminal);
        replaced(window)
    };
    let glass = change(root, &original, "see-through");
    let visual = conn.get_geometry(glass.parse::<u32>().unwrap()).unwrap().reply().unwrap();
    assert_eq!(visual.depth, 32);
    let shot = |label| image::open(app.shot(label).unwrap()).unwrap().into_rgba8()[(1, 1)].0[3];
    assert_eq!(shot("clear"), 0);
    let solid = change(x11rb::NONE, &glass, "solid");
    let glass = change(root, &solid, "see-through");
    assert_eq!(app.try_run("layout.reset", &[])["ok"], true);
    let reset = app.until("solid and framed", |s| {
        s["window"]["granted"]["title-bar"] == "shown" && s["window"]["focused"] == true
    });
    assert_eq!(reset["window"]["granted"]["behind"], "solid");
    assert!(reset["window"]["reason"].is_null());
    replaced(&glass);
    assert_eq!(shot("solid"), 255);
    app.on_x("xdotool", &["type", "+2))"]);
    app.on_x("xdotool", &["key", "Return"]);
    app.until("the same command completed", |s| {
        focused(s).is_some_and(|p| p["terminal"] == terminal && shows(p, "preserved-42"))
    });
}

#[cfg(target_os = "linux")]
fn choose_clear_window(app: &Smoke) -> Value {
    let folder = app.config.join("layouts/clear-window");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("layout.json");
    let layout =
        r#"{"format":1,"window":{"behind":"see-through","title-bar":"hidden"},"root":{"type":"panes","padding":24}}"#;
    std::fs::write(&file, layout).unwrap();
    app.until("clear window listed", |s| {
        s["window"]["layout"]["names"].as_array().unwrap().contains(&json!("clear-window"))
    });
    assert_eq!(app.try_run("layout.switch", &["clear-window"])["ok"], true);
    app.until("clear window picked", |s| shows_layout(s, "clear-window"))
}

#[cfg(target_os = "linux")]
fn wayland_window() {
    let app = Smoke::new("layout-window");
    let before = app.until_ready();
    let terminal = focused(&before).unwrap()["terminal"].clone();
    let state = choose_clear_window(&app);
    assert_eq!(state["window"]["granted"]["behind"], "see-through");
    assert_eq!(state["window"]["granted"]["title-bar"], "hidden");
    assert_eq!(focused(&state).unwrap()["terminal"], terminal);
    assert_eq!(image::open(app.shot("clear").unwrap()).unwrap().into_rgba8()[(1, 1)].0[3], 0);
    assert_eq!(app.try_run("layout.reset", &[])["ok"], true);
    let reset = app.until("solid and framed", |s| s["window"]["granted"]["title-bar"] == "shown");
    assert_eq!(reset["window"]["granted"]["behind"], "solid");
    assert_eq!(focused(&reset).unwrap()["terminal"], terminal);
}

#[path = "layout_files/automation.rs"]
mod automation;
#[path = "layout_files/editor.rs"]
mod editor;
#[cfg(target_os = "linux")]
#[path = "layout_files/native.rs"]
mod native;

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layout_pickers() {
    let app = Smoke::new("layout-pickers");
    let ready = app.until_ready();
    let built_in = ready["window"]["layout"]["names"].as_array().unwrap().len();
    let custom = 12;
    let total = built_in + custom;
    for i in 0..custom {
        let folder = app.config.join(format!("layouts/desk-{i:02}"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("layout.json"), WORK).unwrap();
    }
    app.until("all folders detected", |s| s["window"]["layout"]["names"].as_array().unwrap().len() == total);
    app.run("settings.open");
    app.click("Settings: Appearance");
    let before = app.settings_file();
    app.click("Layout: Yori");
    app.until("layouts under Theme", |s| s["dropdown"]["row"] == "layout");
    app.click("Layout option: desk-00");
    app.until("the window switched", |s| shows_layout(s, "desk-00") && s["dropdown"].is_null());
    assert_eq!(app.settings_file(), before);

    app.key("cmd-k");
    app.type_text("switch layout");
    app.click("Switch layout");
    let s = app.until("fresh layout search", |s| s["jump"]["query"] == "" && jump_items(s).len() == total);
    assert!(jump_items(&s).iter().all(|item| item["kind"] == "layout"));
    assert_eq!(jump_items(&s)[built_in]["detail"], "current");
    assert!(jump_items(&s)[total - 1]["rect"].is_null());
    app.input(json!([{"type":"scroll","x":400,"y":300,"rows":20}]));
    let s = app.until("last layout visible", |s| s["jump"]["items"][total - 1]["rect"].is_object());
    app.click_rect(&s["jump"]["items"][total - 1]["rect"]);
    app.until("clicked layout", |s| shows_layout(s, "desk-11") && s["jump"].is_null());

    app.key("cmd-k");
    app.type_text("switch layout");
    app.key("enter");
    app.until("layouts by keyboard", |s| s["jump"]["items"][0]["kind"] == "layout");
    app.type_text("yori");
    app.key("enter");
    app.until("back to Yori", |s| shows_layout(s, "yori") && s["jump"].is_null());
    assert_eq!(app.settings_file(), before);
}

fn waves(name: &'static str, plays: &str, reduce: &str, layers: usize) -> Smoke {
    let app = Smoke::with_settings(
        name,
        Some("cursor_blink = false\n"),
        (800., 600.),
        &[("YORI_TEST_REDUCE_MOTION", reduce)],
    );
    install_waves(app, plays, layers)
}

fn install_waves(app: Smoke, plays: &str, layers: usize) -> Smoke {
    let before = app.until_ready();
    assert_eq!(before["window"]["pictures"]["animation_wakes"], 0);
    let folder = app.config.join("layouts/waves");
    std::fs::create_dir_all(&folder).unwrap();
    {
        let mut gif = image::codecs::gif::GifEncoder::new(std::fs::File::create(folder.join("waves.gif")).unwrap());
        gif.set_repeat(image::codecs::gif::Repeat::Infinite).unwrap();
        for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
            gif.encode_frame(image::Frame::from_parts(
                image::RgbaImage::from_pixel(8, 8, image::Rgba(color)),
                0,
                0,
                image::Delay::from_numer_denom_ms(80, 1),
            ))
            .unwrap();
        }
    }
    let pictures = vec![json!({"image":"waves.gif","plays":plays}); layers];
    let layout = json!({"format":1,"root":{"type":"panes","padding":20,"look":{
        "background":pictures,"each-pane":{"blur-behind":2}
    }}});
    std::fs::write(folder.join("layout.json"), layout.to_string()).unwrap();
    app.until("waves listed", |s| s["window"]["layout"]["names"].to_string().contains("waves"));
    app.run_with("layout.switch", &["waves"]);
    app.until("first frame visible", |s| s["window"]["pictures"]["visible"].as_u64() > Some(0));
    app
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn moving_pictures_stay_still_when_disabled() {
    for (name, plays, reduce) in [("reduced", "always", "1"), ("still", "never", "0")] {
        let app = waves(name, plays, reduce, 1);
        assert_eq!(pixel(&pixels(&app.shot("still").unwrap()), 1., 1., 1.), [255, 0, 0]);
        let s = app.state();
        let counts = &s["window"]["pictures"];
        assert_eq!(counts["playing"], false, "{counts}");
        assert_eq!(counts["animation_wakes"], 0, "{counts}");
    }
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn moving_pictures() {
    let app = waves("motion", "focused", "0", 1);
    app.input(json!([{"type":"focus","focused":true}]));
    let moving = app.until("three consecutive steps with no scene build", |s| {
        s["window"]["pictures"]["consecutive_replays"].as_u64() >= Some(3)
    });
    let counts = &moving["window"]["pictures"];
    assert_eq!(counts["animation_builds"], 0, "{counts}");
    assert!(counts["scene_builds"].as_u64() > Some(0), "{counts}");
    assert!(counts["animation_steps"].as_u64().unwrap() >= 3, "{counts}");
    assert_eq!(pixel(&pixels(&app.shot("first").unwrap()), 1., 1., 1.), [255, 0, 0]);
    app.input(json!([{"type":"window","action":"occlude"}]));
    let hidden = app.until("hidden playback paused", |s| s["window"]["pictures"]["playing"] == false);
    // A quiet interval is itself the check, spanning three GIF frame deadlines.
    std::thread::sleep(Duration::from_millis(240));
    assert_eq!(hidden["window"]["pictures"]["animation_wakes"], app.state()["window"]["pictures"]["animation_wakes"]);
    app.input(json!([{"type":"window","action":"reveal"}]));
    app.until("resumed", |s| {
        s["window"]["pictures"]["animation_steps"].as_u64() > hidden["window"]["pictures"]["animation_steps"].as_u64()
    });
    app.input(json!([{"type":"focus","focused":false}]));
    app.until("focused playback paused", |s| s["window"]["pictures"]["playing"] == false);
    app.run("layout.reset");
    app.until("reset stops playback", |s| shows_layout(s, "yori") && s["window"]["pictures"]["playing"] == false);
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn moving_pictures_report_the_fifth_layer() {
    let app = waves("limit", "always", "0", 5);
    let state = app.until("playing", |s| s["window"]["pictures"]["animation_steps"].as_u64() > Some(0));
    assert!(state["problems"].to_string().contains("first four"), "{}", state["problems"]);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn moving_pictures_follow_x11_hidden_without_focus_or_geometry_changes() {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode};
    use x11rb::wrapper::ConnectionExt as _;
    if std::env::var_os("YORI_SMOKE_WAYLAND").is_some() {
        return;
    }
    let mut app = Smoke::build("minimized", None, (800., 600.), &[("YORI_TEST_REDUCE_MOTION", "0")], true, false);
    app.launch();
    let app = install_waves(app, "always", 1);
    app.until("playing", |s| s["window"]["pictures"]["animation_steps"].as_u64() > Some(0));
    let (_, display) = app.own_x.as_ref().unwrap();
    let (conn, _) = x11rb::connect(Some(display)).unwrap();
    let window =
        app.on_x("xdotool", &["search", "--sync", "--onlyvisible", "--class", "yori"]).trim().parse::<u32>().unwrap();
    let atom = |name| conn.intern_atom(false, name).unwrap().reply().unwrap().atom;
    let state = atom(b"_NET_WM_STATE");
    let hidden = atom(b"_NET_WM_STATE_HIDDEN");
    conn.change_property32(PropMode::REPLACE, window, state, AtomEnum::ATOM, &[hidden]).unwrap().check().unwrap();
    let paused = app.until("minimized", |s| s["window"]["pictures"]["playing"] == false);
    conn.delete_property(window, state).unwrap().check().unwrap();
    app.until("restored", |s| {
        s["window"]["pictures"]["animation_steps"].as_u64() > paused["window"]["pictures"]["animation_steps"].as_u64()
    });
}
