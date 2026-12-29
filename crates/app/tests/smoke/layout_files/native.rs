//! Each native check has its own display and its own selection owners.
use super::*;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt;
use x11rb::wrapper::ConnectionExt as _;

fn wayland() -> bool {
    std::env::var_os("YORI_SMOKE_WAYLAND").is_some()
}

fn display(app: &Smoke) -> (x11rb::rust_connection::RustConnection, u32) {
    let (_, display) = app.own_x.as_ref().unwrap();
    let (conn, screen) = x11rb::connect(Some(display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let selection = conn.intern_atom(false, format!("_NET_WM_CM_S{screen}").as_bytes()).unwrap().reply().unwrap().atom;
    conn.set_selection_owner(root, selection, x11rb::CURRENT_TIME).unwrap().check().unwrap();
    (conn, root)
}

fn native(app: &Smoke) -> String {
    app.on_x("xdotool", &["search", "--sync", "--onlyvisible", "--class", "yori"])
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn resize_keeps_the_active_group_and_an_open_field() {
    let app = Smoke::new("resize-group");
    app.until_ready();
    let folder = app.config.join("layouts/pair");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("layout.json"),
        r#"{"format":1,"window":{"title-bar":"hidden"},
    "root":{"type":"row","padding":0,"children":[{"type":"panes","id":"left"},{"type":"panes","id":"right"}]}}"#,
    )
    .unwrap();
    app.until("pair listed", |s| s["window"]["layout"]["names"].to_string().contains("pair"));
    app.run_with("layout.switch", &["pair"]);
    let state = app.until("first group focused", |s| block(s, "left").is_some_and(|b| b["keyboard"] == true));
    let (_, y, _, h) = rect(&block(&state, "right").unwrap()["content"]);
    let width = state["window"]["width"].as_f64().unwrap();
    let edge = json!([{"type":"pointer","action":"click","x":width-2.,"y":y+h/2.}]);
    app.input(edge.clone());
    assert_eq!(block(&app.state(), "left").unwrap()["keyboard"], true);
    app.run("jump");
    app.type_text("keep");
    app.input(edge);
    assert_eq!(app.state()["jump"]["query"], "keep");
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn background_reload_preserves_terminal_and_viewer_preedit() {
    if wayland() {
        return;
    }
    let app = Smoke::on_own_x11("background-reload");
    let current = app.until_ready()["window"]["id"].clone();
    let original = native(&app);
    let (_conn, _) = display(&app);
    app.run("window.new");
    let state = app.until("two windows", |s| s["windows"].as_array().unwrap().len() == 2);
    let other = state["windows"].as_array().unwrap().iter().find(|w| w["id"] != current).unwrap()["id"].clone();
    app.on_x("xdotool", &["windowfocus", "--sync", &original]);
    app.until("first window focused", |s| s["window"]["id"] == current && s["window"]["focused"] == true);
    let folder = app.config.join("layouts/background");
    std::fs::create_dir_all(&folder).unwrap();
    let save = |behind: &str| {
        std::fs::write(
            folder.join("layout.json"),
            json!({"format":1,"window":{"behind":behind},"root":{"type":"panes"}}).to_string(),
        )
        .unwrap()
    };
    save("solid");
    app.until("layout listed", |s| s["window"]["layout"]["names"].to_string().contains("background"));
    assert_eq!(app.ask(json!({"cmd":"do","command":"layout.switch","args":["background"],"window":other}))["ok"], true);
    let reload = |behind: &str| {
        app.input(json!([{"type":"ime","preedit":"にほ","window":current}]));
        save(behind);
        wait_until(WAIT, "background window changed", || {
            let s = app.ask(json!({"cmd":"state","window":other}));
            if s["window"]["granted"]["behind"] == behind { Ok(()) } else { Err(s["window"].clone()) }
        });
        assert_eq!(app.on_x("xdotool", &["getwindowfocus"]), original);
        app.ask(json!({"cmd":"state","window":current}))
    };
    let terminal = reload("see-through");
    assert_eq!(focused(&terminal).unwrap()["marked_text"], "にほ");
    app.input(json!([{"type":"ime","preedit":""}]));
    std::fs::write(app.h().join("notes.txt"), "notes").unwrap();
    app.run_with("file.open", &[&app.local_name(), "notes.txt"]);
    app.until("editable viewer", |s| s["viewer"]["state"] == "shown");
    assert_eq!(reload("solid")["window"]["viewer_preedit"], true);
}
