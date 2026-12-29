use super::super::keymap::{Keymap, Platform};
use super::super::layout::Rect;
use super::super::workspace::Geometry;
use super::*;

/// A workspace connected to its daemon, with its first tab's pane laid out.
fn workspace() -> Workspace {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), None);
    w.set_geometry(Geometry {
        pane_area: Some(Rect::new(268.0, 44.0, 1164.0, 848.0)),
        cell_w: 8.0,
        cell_h: 20.0,
        gap: 6.0,
        border: 1.0,
        bar: 25.0,
        pad_y: 10.0,
        pad_x: 14.0,
        chat: None,
        shells: None,
    });
    w.on_connected();
    w.on_sessions(vec![]);
    w
}

#[test]
fn sidebar_privacy_is_the_listed_fact_and_never_guessed_for_cached_sessions() {
    let mut workspace = workspace();
    for shared in [false, true] {
        let mut session =
            super::super::workspace::tests::terminal("#0000000000000042", yori_client::TerminalState::Running);
        session.shared = shared;
        workspace.on_sessions(vec![session]);
        assert_eq!(state(&workspace, &UiFacts::default())["sidebar"]["sessions"][0]["shared"], shared);
    }
    workspace.machines.local_mut().sessions[0].source = super::super::machines::Source::LaunchCache;
    assert!(state(&workspace, &UiFacts::default())["sidebar"]["sessions"][0]["shared"].is_null());
}

/// An object's keys, and the keys expected, both sorted.
fn keys<'a>(v: &'a Value, expected: &[&'a str]) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut got: Vec<&str> = v.as_object().expect("an object").keys().map(String::as_str).collect();
    let mut expected = expected.to_vec();
    got.sort_unstable();
    expected.sort_unstable();
    (got, expected)
}

const TOP_LEVEL_KEYS: &[&str] = &[
    "language",
    "windows",
    "limits",
    "window",
    "daemon",
    "sounds",
    "echo",
    "notifications",
    "sidebar",
    "tabs",
    "strip",
    "active_tab",
    "panes",
    "focus",
    "zoomed",
    "prompt",
    "message",
    "footer",
    "new_build",
    "update_pill",
    "reopens",
    "raises",
    "raised",
    "editor_opens",
    "hover",
    "hover_link",
    "links",
    "perf",
    "jump",
    "share",
    "new_tab_menu",
    "pane_menu",
    "person_card",
    "dropdown",
    "ssh_card",
    "quick_actions",
    "quick_start",
    "agent_picker",
    "handover",
    "settings",
    "snippets",
    "agents_view",
    "connect",
    "connect_anywhere_unavailable",
    "viewer",
    "viewers",
    "changes",
    "history",
    "chat",
    "mic",
    "worktrees",
    "forwards",
    "switcher",
];

#[test]
fn state_says_every_key_it_always_has() {
    let w = workspace();
    let s = state(&w, &UiFacts::default());
    let (got, expected) = keys(&s, TOP_LEVEL_KEYS);
    assert_eq!(got, expected);
    let (got, expected) = keys(
        &s["panes"][0],
        &[
            "id",
            "tab",
            "terminal",
            "attachments",
            "session",
            "machine",
            "focused",
            "shown",
            "rect",
            "cells",
            "size",
            "state",
            "note",
            "refused",
            "exit_code",
            "title",
            "kept",
            "program",
            "folder",
            "driving",
            "driver",
            "asking",
            "askers",
            "card",
            "announced",
            "others",
            "cropped",
            "marked_text",
            "error",
            "bells",
            "replies_dropped",
            "bell_shown",
            "bell_unseen",
            "agent",
            "selection",
            "mouse_tracking",
            "alternate_screen",
            "cursor",
            "rows",
            "terminal_rect",
            "scroll",
            "drawn",
            "bar",
            "find",
            "name",
            "session_name",
            "predicted",
            "rollbacks",
        ],
    );
    assert_eq!(got, expected);
    let (got, expected) = keys(
        &s["tabs"][0],
        &[
            "id",
            "window",
            "kind",
            "title",
            "session",
            "group",
            "dimmed",
            "dulled",
            "structure",
            "state",
            "shown",
            "asker",
            "bell",
            "echo",
            "focus",
            "panes",
        ],
    );
    assert_eq!(got, expected);
    let (got, expected) = keys(
        &s["sidebar"],
        &[
            "visible", "rail", "scroll", "rows_top", "machine", "machines", "note", "sessions", "shared", "agents",
            "pins", "files", "menu",
        ],
    );
    assert_eq!(got, expected);
    let (got, expected) = keys(
        &s["sidebar"]["machines"][0],
        &[
            "id",
            "name",
            "kind",
            "state",
            "detail",
            "tooltip",
            "meta",
            "meta_short",
            "label",
            "this",
            "starred",
            "collapsed",
            "addresses",
            "ssh",
            "ssh_port",
            "sessions",
            "kept_unseen",
            "folders",
            "worktrees",
            "hidden_shown",
            "installed",
        ],
    );
    assert_eq!(got, expected);
}

#[test]
fn a_pane_laid_out_says_its_rectangle_and_its_terminals() {
    let w = workspace();
    let s = state(&w, &UiFacts::default());
    let pane = &s["panes"][0];
    assert_eq!(pane["rect"], json!({"x": 268.0, "y": 44.0, "width": 1164.0, "height": 848.0}));
    // Inside its border, bar and padding.
    assert_eq!(pane["terminal_rect"], json!({"x": 283.0, "y": 80.0, "width": 1134.0, "height": 801.0}));
    assert_eq!((pane["shown"].clone(), pane["focused"].clone()), (json!(true), json!(true)));
}

#[test]
fn a_tab_says_which_of_the_apps_views_it_shows_else_terminals() {
    let mut w = workspace();
    assert_eq!(state(&w, &UiFacts::default())["tabs"][0]["kind"], "terminals");
    let focus = w.layout.stored_focus().expect("a focused pane");
    w.settings_tab = Some(focus);
    assert_eq!(state(&w, &UiFacts::default())["tabs"][0]["kind"], "settings");
}

#[test]
fn a_pin_says_whether_its_daemon_has_kept_it() {
    use super::super::commands::Command;
    use super::super::workspace::Effect;
    let mut w = workspace();
    w.run(Command::Pin, &["box".into(), "api".into()]).unwrap();
    let effects = w.take_effects();
    let Some(Effect::EditPins { machine, op, edit: yori_client::PinEdit::Pin { pin, .. } }) =
        effects.into_iter().find(|e| matches!(e, Effect::EditPins { .. }))
    else {
        panic!("no pin edit")
    };
    // Sent as typed: drawn at once, its quick actions waiting.
    let pin_state = |w: &Workspace| state(w, &UiFacts::default())["sidebar"]["pins"][0].clone();
    assert_eq!(pin_state(&w)["kept"], false, "{}", pin_state(&w));
    let kept = yori_client::Pin { id: pin, folder: "/srv/me/api".into() };
    w.on_machine_pins(
        &machine,
        Some(yori_client::Pins { pinned: vec![yori_client::Pinned::Pin(kept)], read_only: None, kept_unseen: 0 }),
    );
    w.on_pins_edited(op, Ok(()));
    assert_eq!(pin_state(&w)["kept"], true, "{}", pin_state(&w));
}

#[test]
fn the_sidebars_menu_says_its_row_and_items() {
    use super::super::workspace::files::SidebarMenuTarget;
    let mut w = workspace();
    assert_eq!(state(&w, &UiFacts::default())["sidebar"]["menu"], json!(null));
    let local = w.machines.local_id().clone();
    w.open_sidebar_menu(SidebarMenuTarget::Machine(local), (10.0, 10.0));
    let menu = state(&w, &UiFacts::default())["sidebar"]["menu"].clone();
    assert_eq!((menu["on"].clone(), menu["path"].clone()), (json!("machine"), json!(null)));
    let item = |label: &str| menu["items"].as_array().unwrap().iter().find(|i| i["label"] == label).cloned();
    assert_eq!(item("Show hidden files").unwrap()["dimmed"], json!(null), "{menu}");
    assert!(item("New file…").unwrap()["dimmed"].is_string(), "its daemon hasn't said it can: {menu}");
}

/// The state's `viewer` once a file called `name`, of `bytes`, was read.
fn viewer_of(name: &str, bytes: &[u8]) -> serde_json::Value {
    let mut w = workspace();
    let local = w.machines.local_id().clone();
    w.open_file(&local, name).unwrap();
    let pane = w.shown_viewer().unwrap().0;
    let doc = super::super::viewer::prepare(name.as_ref(), bytes, bytes.len() as u64, false, &Default::default());
    let stamp = yori_client::files::test_stamp(1);
    w.viewers.get_mut(&pane).unwrap().take_read(std::path::Path::new("/w").join(name), stamp, doc);
    state(&w, &UiFacts::default())["viewer"].clone()
}

#[test]
fn a_viewer_says_its_mode_its_picture_and_its_markdown() {
    let text = viewer_of("a.txt", b"hi\n");
    assert_eq!([&text["mode"], &text["image"], &text["markdown"]], [&json!(null); 3]);
    let md = viewer_of("a.md", b"# Title\n\n- one\n\n```rust\nfn main() {}\n```\n");
    assert_eq!(md["mode"], "preview");
    assert_eq!(md["markdown"]["blocks"], json!(["heading", "list", "code"]));
    assert_eq!(md["markdown"]["texts"], json!(["Title", "one", "fn main() {}"]));
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="4"><rect width="8" height="4"/></svg>"#;
    let svg = viewer_of("a.svg", svg);
    assert_eq!((svg["image"]["width"].clone(), svg["image"]["zoom"].clone()), (json!(8), json!("fit")), "{svg}");
    let broken = viewer_of("a.png", b"\x89PNG\r\n\x1a\nbroken");
    assert!(broken["image"]["error"].as_str().unwrap().contains("couldn't decode"), "{broken}");
}
