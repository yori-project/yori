//! Each native check has its own display and its own selection owners.
use super::*;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode};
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

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn failed_first_frame_keeps_the_old_window_and_input() {
    if wayland() {
        return;
    }
    for fault in ["acquire", "present"] {
        let mut app =
            Smoke::build("first-frame", None, (960., 640.), &[("YORI_TEST_SURFACE_FAILURE", fault)], true, false);
        app.launch();
        app.until_ready();
        let original = native(&app);
        let (_conn, _) = display(&app);
        app.on_x("xdotool", &["windowfocus", "--sync", &original]);
        app.until("focused", |s| s["window"]["focused"] == true);
        let state = choose_clear_window(&app);
        assert_eq!(state["window"]["reason"], "window-failed");
        assert_eq!(state["window"]["granted"]["behind"], "solid");
        assert_eq!(native(&app), original);
        app.on_x("xdotool", &["type", "echo $((31+11))"]);
        app.on_x("xdotool", &["key", "Return"]);
        app.until("old window takes input", |s| focused(s).is_some_and(|p| shows(p, "42")));
    }
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn external_fullscreen_draws_solid_and_disables_handles() {
    if wayland() {
        return;
    }
    let app = Smoke::on_own_x11("external-fullscreen");
    app.until_ready();
    let (conn, _) = display(&app);
    choose_clear_window(&app);
    let id = native(&app).parse::<u32>().unwrap();
    let atom = |name: &[u8]| conn.intern_atom(false, name).unwrap().reply().unwrap().atom;
    let state = atom(b"_NET_WM_STATE");
    let full = atom(b"_NET_WM_STATE_FULLSCREEN");
    let max = [atom(b"_NET_WM_STATE_MAXIMIZED_HORZ"), atom(b"_NET_WM_STATE_MAXIMIZED_VERT")];
    for (property, alpha, handles) in [(&[full][..], 255, false), (&max[..], 0, false), (&[][..], 0, true)] {
        conn.change_property32(PropMode::REPLACE, id, state, AtomEnum::ATOM, property).unwrap().check().unwrap();
        app.until("effective state drawn", |s| {
            s["window"]["resize_handles"] == handles && s["window"]["clear_alpha"] == alpha
        });
        assert_eq!(image::open(app.shot("fullscreen").unwrap()).unwrap().into_rgba8()[(1, 1)][3], alpha);
    }
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn rejected_blur_honours_the_layout_fallback() {
    if wayland() {
        return;
    }
    let mut app =
        Smoke::build("rejected-blur", None, (960., 640.), &[("YORI_TEST_SURFACE_FAILURE", "blur")], true, false);
    app.launch();
    app.until_ready();
    let (conn, root) = display(&app);
    let atom = conn.intern_atom(false, b"_KDE_NET_WM_BLUR_BEHIND_REGION").unwrap().reply().unwrap().atom;
    conn.change_property32(PropMode::REPLACE, root, atom, AtomEnum::CARDINAL, &[]).unwrap().check().unwrap();
    for fallback in ["solid", "see-through"] {
        let folder = app.config.join("layouts").join(fallback);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("layout.json"),
            json!({"format":1,"window":{"behind":"blur","if-no-blur":fallback},"root":{"type":"panes"}}).to_string(),
        )
        .unwrap();
        app.until("layout listed", |s| s["window"]["layout"]["names"].as_array().unwrap().contains(&json!(fallback)));
        app.run_with("layout.switch", &[fallback]);
        let state = app.until("blur requested", |s| shows_layout(s, fallback));
        assert_eq!(state["window"]["reason"], "no-blur");
        assert_eq!(state["window"]["granted"]["behind"], fallback);
    }
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn a_failed_live_change_restores_or_recreates_before_drawing() {
    if !wayland() {
        return;
    }
    for fault in ["configure", "restore"] {
        let app = Smoke::with_settings("live-restore", None, (960., 640.), &[("YORI_TEST_SURFACE_FAILURE", fault)]);
        app.until_ready();
        let state = choose_clear_window(&app);
        assert_eq!(state["window"]["reason"], "window-failed");
        assert_eq!(state["window"]["granted"]["behind"], "solid");
        app.type_text("echo $((31+11))\n");
        app.until("rendered after failure", |s| {
            s["perf"]["frames"].as_u64() > state["perf"]["frames"].as_u64()
                && focused(s).is_some_and(|p| shows(p, "42"))
        });
        app.run("layout.reset");
        app.until("reset", |s| shows_layout(s, "yori"));
    }
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn managed_activation_follows_mapping() {
    use x11rb::protocol::{
        Event,
        xproto::{ChangeWindowAttributesAux, EventMask},
    };
    if wayland() {
        return;
    }
    let app = Smoke::on_own_x11("managed-map");
    app.until_ready();
    let (conn, root) = display(&app);
    let active = conn.intern_atom(false, b"_NET_ACTIVE_WINDOW").unwrap().reply().unwrap().atom;
    conn.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT),
    )
    .unwrap()
    .check()
    .unwrap();
    let original = native(&app);
    app.on_x("xdotool", &["windowfocus", "--sync", &original]);
    app.until("focused", |s| s["window"]["focused"] == true);
    choose_clear_window(&app);
    let mut mapped = None;
    wait_until(WAIT, "activation request after MapNotify", || {
        while let Some(event) = conn.poll_for_event().unwrap() {
            match event {
                Event::MapRequest(e) => conn.map_window(e.window).unwrap().check().unwrap(),
                Event::MapNotify(e) => mapped = Some(e.window),
                Event::ClientMessage(e) if e.type_ == active => {
                    assert_eq!(Some(e.window), mapped);
                    return Ok(());
                }
                _ => {}
            }
        }
        Err(mapped)
    });
}

#[test]
#[ignore = "needs two graphics devices and X11"]
fn migration_keeps_both_windows_on_one_working_device() {
    if wayland() {
        return;
    }
    for fault in ["device", "secondary", "resident", "present", "none"] {
        let mut app = Smoke::build(
            "migration",
            None,
            (960., 640.),
            &[("YORI_TEST_MIGRATE", "1"), ("YORI_TEST_SURFACE_FAILURE", fault)],
            true,
            false,
        );
        app.launch();
        let first = app.until_ready()["window"]["id"].clone();
        let (_conn, _) = display(&app);
        app.run("window.new");
        app.until("new current window", |s| s["window"]["id"] != first && s["windows"].as_array().unwrap().len() == 2);
        let before = native(&app);
        let state = choose_clear_window(&app);
        let expected = match fault {
            "none" => Value::Null,
            "present" | "secondary" => json!("window-failed"),
            _ => json!("device-failed"),
        };
        assert_eq!(state["window"]["reason"], expected, "{fault}");
        if fault != "none" {
            assert_eq!(native(&app), before);
        }
        for id in [first, state["window"]["id"].clone()] {
            app.input(json!([{"type":"text","text":"echo $((31+11))\n","window":id}]));
            wait_until(WAIT, "working window after migration", || {
                let s = app.ask(json!({"cmd":"state","window":id}));
                if focused(&s).is_some_and(|p| shows(p, "42")) { Ok(()) } else { Err(s["window"].clone()) }
            });
        }
    }
}

struct DesktopProcess(Child);
impl Drop for DesktopProcess {
    fn drop(&mut self) {
        let _ = self.0.kill();
        self.0.wait().unwrap();
    }
}

#[derive(Debug)]
enum DesktopRole {
    Manager,
    Compositor,
}

fn desktop_process(app: &Smoke, program: std::ffi::OsString, role: DesktopRole) -> DesktopProcess {
    let display = &app.own_x.as_ref().unwrap().1;
    let (conn, screen) = x11rb::connect(Some(display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let atom = conn.intern_atom(false, b"_NET_WM_CM_S0").unwrap().reply().unwrap().atom;
    let mut command = Command::new(program);
    command.env_clear().env("HOME", &app.root).env("DISPLAY", display).env("PATH", "/usr/bin:/bin");
    for name in ["LD_LIBRARY_PATH", "XDG_DATA_DIRS"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let mut desktop = DesktopProcess(command.spawn().unwrap());
    wait_until(WAIT, "desktop ready", || {
        assert!(desktop.0.try_wait().unwrap().is_none());
        let ready = match role {
            DesktopRole::Manager => conn
                .get_window_attributes(root)
                .unwrap()
                .reply()
                .unwrap()
                .all_event_masks
                .contains(x11rb::protocol::xproto::EventMask::SUBSTRUCTURE_REDIRECT),
            DesktopRole::Compositor => conn.get_selection_owner(atom).unwrap().reply().unwrap().owner != 0,
        };
        ready.then_some(()).ok_or(&role)
    });
    desktop
}

#[test]
#[ignore = "requires YORI_SMOKE_X11_WM and YORI_SMOKE_X11_COMPOSITOR"]
fn managed_geometry_and_real_pointer_gestures() {
    if wayland() {
        return;
    }
    let Some(wm) = std::env::var_os("YORI_SMOKE_X11_WM") else { return };
    let mut app = Smoke::build("managed-geometry", None, (960., 640.), &[], true, false);
    let _manager = desktop_process(&app, wm, DesktopRole::Manager);
    let _compositor =
        desktop_process(&app, std::env::var_os("YORI_SMOKE_X11_COMPOSITOR").unwrap(), DesktopRole::Compositor);
    app.launch();
    app.until_ready();
    app.until("focused", |s| s["window"]["focused"] == true);
    app.input(json!([{"type":"ime","preedit":"にほ"}]));
    app.run("window.maximize");
    app.until("maximized", |s| s["window"]["width"].as_f64() == Some(1280.));
    let (conn, screen) = x11rb::connect(Some(&app.own_x.as_ref().unwrap().1)).unwrap();
    let root = conn.setup().roots[screen].root;
    use x11rb::protocol::xproto::{ChangeWindowAttributesAux, EventMask};
    conn.change_window_attributes(root, &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY))
        .unwrap()
        .check()
        .unwrap();
    choose_clear_window(&app);
    let state = app.until("maximized replacement", |s| {
        s["window"]["width"].as_f64() == Some(1280.) && s["window"]["resize_handles"] == false
    });
    assert_eq!(focused(&state).unwrap()["marked_text"], "にほ");
    let id = wait_until(WAIT, "replacement has native focus", || {
        let id = conn.get_input_focus().unwrap().reply().unwrap().focus;
        (id > 1 && id != root && native(&app) == id.to_string()).then_some(id).ok_or(id)
    });
    let created = wait_until(WAIT, "replacement creation bounds", || {
        while let Some(event) = conn.poll_for_event().unwrap() {
            if let x11rb::protocol::Event::CreateNotify(e) = event
                && e.window == id
            {
                return Ok((e.width, e.height));
            }
        }
        Err(id)
    });
    assert_eq!(created, (960, 640), "replacement must be created with normal client bounds");
    let xid = id.to_string();
    app.input(json!([{"type":"ime","preedit":""}]));
    let geometry = || conn.get_geometry(id).unwrap().reply().unwrap();
    let double = || {
        app.on_x(
            "xdotool",
            &[
                "mousemove",
                "--window",
                &xid,
                "200",
                "16",
                "mousedown",
                "1",
                "sleep",
                "0.08",
                "mouseup",
                "1",
                "sleep",
                "0.08",
                "click",
                "1",
            ],
        )
    };
    double();
    app.until("restored client size", |s| {
        s["window"]["width"].as_f64() == Some(960.)
            && s["window"]["height"].as_f64() == Some(640.)
            && s["window"]["resize_handles"] == true
    });
    double();
    app.until("double click maximized", |s| s["window"]["width"].as_f64() == Some(1280.));
    app.run("window.maximize");
    app.until("restored", |s| s["window"]["width"].as_f64() == Some(960.));
    managed_fullscreen(&app, &conn, root, id);
    let position = || conn.translate_coordinates(id, root, 0, 0).unwrap().reply().unwrap().dst_x;
    let start = position();
    conn.change_window_attributes(id, &ChangeWindowAttributesAux::new().event_mask(EventMask::LEAVE_WINDOW))
        .unwrap()
        .check()
        .unwrap();
    let travel = if start < 100 { "40" } else { "-40" };
    let drag = conn.intern_atom(false, b"_NET_WM_MOVERESIZE").unwrap().reply().unwrap().atom;
    for (x, y, dx) in [("300", "16", travel), ("958", "240", "-40")] {
        // Discard move requests from the double clicks. A passive grab
        // on button press can also precede the app's actual drag request.
        while conn.poll_for_event().unwrap().is_some() {}
        app.on_x("xdotool", &["mousemove", "--window", &xid, x, y, "mousedown", "1"]);
        let mut requested = false;
        wait_until(WAIT, "window manager grabbed the pointer", || {
            use x11rb::protocol::{Event, xproto::NotifyMode};
            while let Some(event) = conn.poll_for_event().unwrap() {
                match event {
                    Event::ClientMessage(msg) if msg.window == id && msg.type_ == drag => requested = true,
                    Event::LeaveNotify(e) if requested && e.event == id && e.mode == NotifyMode::GRAB => return Ok(()),
                    _ => {}
                }
            }
            Err((x, y, requested, position(), geometry().width))
        });
        // Send motion separately from release so an outline-only manager
        // can process it before committing the gesture.
        for _ in 0..2 {
            app.on_x("xdotool", &["mousemove_relative", "--sync", "--", dx, "0"]);
        }
        app.on_x("xdotool", &["mouseup", "1"]);
        wait_until(WAIT, "native drag committed", || {
            let width = geometry().width;
            let left = position();
            if (y == "16" && left != start) || (y == "240" && width < 960) {
                Ok(())
            } else {
                Err((x, y, width, left, start))
            }
        });
    }
}

fn managed_fullscreen(app: &Smoke, conn: &x11rb::rust_connection::RustConnection, root: u32, window: u32) {
    use x11rb::protocol::xproto::{ClientMessageEvent, EventMask};
    let atom = |name: &[u8]| conn.intern_atom(false, name).unwrap().reply().unwrap().atom;
    let state = atom(b"_NET_WM_STATE");
    let full = atom(b"_NET_WM_STATE_FULLSCREEN");
    let before = conn.get_geometry(window).unwrap().reply().unwrap();
    for (action, alpha, width) in [(1, 255, 1280), (0, 0, before.width)] {
        let event = ClientMessageEvent::new(32, window, state, [action, full, 0, 2, 0]);
        conn.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, event)
            .unwrap()
            .check()
            .unwrap();
        app.until("external fullscreen and restore", |s| {
            s["window"]["width"].as_f64() == Some(width as f64)
                && s["window"]["clear_alpha"] == alpha
                && s["window"]["resize_handles"] == (action == 0)
        });
    }
}

#[test]
#[ignore = "requires two graphics devices and X11"]
fn reload_migrates_an_open_review_without_closing_its_editor() {
    if wayland() {
        return;
    }
    let mut app = Smoke::build("review-migration", None, (960., 640.), &[("YORI_TEST_MIGRATE", "1")], true, false);
    app.launch();
    let source = app.until_ready()["focus"].as_str().unwrap().to_owned();
    let (_conn, _) = display(&app);
    let folder = app.config.join("layouts/review");
    std::fs::create_dir_all(&folder).unwrap();
    let save = |behind: &str| {
        std::fs::write(
            folder.join("layout.json"),
            json!({"format":1,"window":{"behind":behind},"root":{"type":"panes"}}).to_string(),
        )
        .unwrap()
    };
    save("solid");
    app.until("review listed", |s| s["window"]["layout"]["names"].to_string().contains("review"));
    app.run_with("layout.switch", &["review"]);
    app.until("solid selected", |s| shows_layout(s, "review"));
    handover::open(&app, &source);
    let id = app.state()["handover"]["review_id"].clone();
    save("see-through");
    let migrated = app.until("drawing on second device", |s| s["window"]["granted"]["behind"] == "see-through");
    assert_eq!(migrated["handover"]["review_id"], id);
    app.input(json!([{"type":"ime","target":"handover","review_id":id,"commit":"after migration"}]));
    app.click("Close brief");
    assert_eq!(app.state()["handover"]["window_open"], true, "unsaved edit needs confirmation");
    app.click("Close brief");
    app.until("review closed", |s| s["handover"].is_null());
}
