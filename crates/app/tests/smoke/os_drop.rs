//! The `os_drop` smoke check: files dragged in by another program are where
//! the pointer is, told by the window system and not by the automation
//! socket. On X11, where a check can be that program.
//! On the smoke suite's own framework (`smoke.rs`).

use super::*;
use crate::x11_drag::Drag;

/// Two files dragged over the sidebar mark the folder under them as they
/// move, and go into the one they are let go on; off the sidebar, one opens.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn os_drop() {
    if compositors().is_some() {
        return;
    }
    let app = Smoke::with_settings("os-drop", Some("cursor_blink = false\n"), (960.0, 640.0), &[]);
    app.until_ready();
    let me = app.local_name();
    let desktop = app.root.join("desktop");
    for folder in [&desktop, &app.h().join("in"), &app.h().join("out")] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let files = [desktop.join("a.txt"), desktop.join("b.txt")];
    for file in &files {
        std::fs::write(file, "dropped\n").unwrap();
    }
    app.run_with("machine.folders", &[&me]);
    let labels = ["in", "out"].map(|folder| format!("Folder {folder} on {me}"));
    let s = app.until("both folders listed", |s| labels.iter().all(|l| yori_automation::state::button(s, l).is_some()));
    let [onto_in, onto_out] = labels.map(|label| {
        let (x, y, _, h) = rect(&yori_automation::state::button(&s, &label).unwrap()["rect"]);
        (x + 24.0, y + h / 2.0)
    });

    let (_, display) = app.env.iter().find(|(name, _)| name == "DISPLAY").expect("an X display");
    let pid = app.app.as_ref().expect("the app runs").id();
    let drag = Drag::onto(display, pid, &files).unwrap();
    drag.move_to(onto_in.0, onto_in.1).unwrap();
    app.until("`in` marked", |s| s["sidebar"]["drop"]["folder"] == "in");
    drag.move_to(onto_out.0, onto_out.1).unwrap();
    app.until("`out` marked", |s| s["sidebar"]["drop"]["folder"] == "out");
    drag.drop_them().unwrap();
    app.until("both added at once", |s| s["message"] == "Added 2 items");
    assert_eq!(std::fs::read_to_string(app.h().join("out/b.txt")).unwrap(), "dropped\n");
    assert!(!app.h().join("in/a.txt").exists());

    let drag = Drag::onto(display, pid, &files[..1]).unwrap();
    drag.move_to(700.0, 400.0).unwrap();
    drag.drop_them().unwrap();
    app.until("a.txt open", |s| s["viewer"]["name"] == "a.txt" && s["viewer"]["state"] == "shown");
}
