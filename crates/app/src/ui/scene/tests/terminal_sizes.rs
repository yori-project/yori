//! What each change of a window asks of the terminals in it: their sizes,
//! and nothing where none changes. In two windows at once, the first with
//! two panes beside each other.

use crate::model::commands::Command;
use crate::model::layout::PaneId;
use crate::model::theme::Theme;
use crate::model::workspace::Effect;
use crate::model::workspace::tests::{T, connected, listed_again, started, terminal};
use crate::ui::chrome;
use crate::ui::scene::geometry;
use bytes::Bytes;
use yori_client::{Event, TerminalId, TerminalState};

const CELL: (f32, f32) = (8.0, 20.0);

/// Terminals resized: whose, their columns and their rows.
type Resized = &'static [(&'static str, u16, u16)];

/// Something done to the first window, and the terminals resized for it.
type Change = (&'static str, fn(&mut T), Resized);

const CHANGES: [Change; 20] = [
    ("the chat opens", |w| run(w, Command::Chat), &[("p3", 45, 38), ("p4", 45, 38)]),
    ("the chat takes the room", |w| run(w, Command::ExpandChat), &[("p3", 18, 38), ("p4", 18, 38)]),
    ("the extension opens beside the chat", |w| w.win_mut().panel.run_sample(), &[]),
    ("the sidebar folds", |w| w.close_sidebar(), &[]),
    ("the extension closes", |w| w.win_mut().panel = Default::default(), &[]),
    ("the chat closes", |w| run(w, Command::CollapseChat), &[("p3", 81, 38), ("p4", 81, 38)]),
    ("the helper's log opens", open_shells, &[("p3", 58, 38), ("p4", 58, 38)]),
    ("the sidebar opens", |w| w.open_sidebar(), &[("p3", 45, 38), ("p4", 45, 38)]),
    ("the sidebar is dragged", |w| w.size_node(&"sidebar".into(), 333.0), &[("p3", 40, 38), ("p4", 40, 38)]),
    ("the window narrows", |w| w.set_window((960.0, 640.0), None), &[("p3", 33, 25), ("p4", 33, 25)]),
    ("the log has closed for want of room", |_| {}, &[]),
    ("it narrows past the sidebar", |w| w.set_window((560.0, 640.0), None), &[("p3", 26, 25), ("p4", 26, 25)]),
    ("the sidebar is asked open", |w| w.open_sidebar(), &[("p3", 17, 25), ("p4", 17, 25)]),
    ("the extension covers the panes", |w| w.win_mut().panel.run_sample(), &[]),
    ("the window widens", |w| w.set_window((1700.0, 1000.0), None), &[("p3", 55, 43), ("p4", 55, 43)]),
    ("the pane fills its tab", |w| drop(w.toggle_zoom(None)), &[("p3", 115, 43)]),
    ("the sidebar fills with sessions", many_sessions, &[]),
    ("the note shows", |w| w.machines.direct_paths = yori_client::DirectPaths::OffNetworksUnreadable, &[]),
    ("the chat opens beside the extension", |w| run(w, Command::Chat), &[("p3", 69, 43), ("p4", 32, 43)]),
    ("the pane goes back", |w| drop(w.toggle_zoom(None)), &[("p3", 32, 43)]),
];

fn run(w: &mut T, command: Command) {
    w.run(command, &[]).unwrap();
}

fn open_shells(w: &mut T) {
    let pane = w.layout.stored_focus().unwrap();
    w.shells_button_click(pane);
}

fn many_sessions(w: &mut T) {
    let mut sessions = listed_again(w.local_sessions());
    sessions.extend((0..60).map(|n| terminal(&format!("job{n}"), TerminalState::Running)));
    w.on_sessions(sessions);
}

/// The terminal asked for starts, driven from here: only a driver's window
/// sizes a terminal.
fn driven(w: &mut T) -> PaneId {
    let pane = started(w);
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    w.on_pane_event(pane, Event::Redraw(Bytes::from_static(b"$ ")));
    pane
}

/// Two panes side by side in one window, the first with a helper of its
/// own; and a second window of one pane.
fn two_windows() -> T {
    let mut w = connected(None, vec![]);
    w.win_mut().quick_start = None;
    let first = driven(&mut w);
    run(&mut w, Command::SplitRight);
    driven(&mut w);
    w.layout.focus(first);
    let mut sessions = listed_again(w.local_sessions());
    let mut helper = terminal("helper", TerminalState::Running).terminals.remove(0);
    helper.id = TerminalId::new("helper");
    helper.session = sessions[0].id.clone();
    helper.parent = w.panes[&first].terminal.clone();
    sessions[0].terminals.push(helper);
    w.on_sessions(sessions);
    w.take_effects();
    let one = w.layout.current();
    run(&mut w, Command::NewWindow);
    driven(&mut w);
    w.set_window((800.0, 700.0), None);
    w.enter(one);
    w
}

/// Every window arranged and measured in `theme`, as before each frame, and
/// the terminals resized for it.
fn resized(w: &mut T, theme: &Theme) -> Vec<(String, u16, u16)> {
    w.layouts.yoris = crate::model::layouts::yoris_tree(&chrome::look_numbers(theme)).into();
    let here = w.layout.current();
    for window in w.layout.windows().to_vec() {
        w.enter(window);
        let measured = geometry(w, theme, CELL);
        w.set_geometry(measured);
    }
    w.enter(here);
    let sizes = w.take_effects().into_iter().filter_map(|effect| match effect {
        Effect::Resize { pane, size, .. } => Some((pane.to_string(), size.cols, size.rows)),
        _ => None,
    });
    sizes.collect()
}

#[track_caller]
fn assert_resized(w: &mut T, theme: &Theme, what: &str, expected: Resized) {
    let expected: Vec<_> = expected.iter().map(|(pane, cols, rows)| (pane.to_string(), *cols, *rows)).collect();
    assert_eq!(resized(w, theme), expected, "{what}");
}

#[test]
fn each_change_of_a_window_resizes_the_terminals_it_makes_room_for_or_takes_it_from() {
    let mut w = two_windows();
    let dark = Theme::dark();
    let first = &[("p6", 141, 40), ("p3", 68, 38), ("p4", 68, 38), ("p6", 61, 28)];
    assert_resized(&mut w, &dark, "first measured", first);
    for (what, change, expected) in CHANGES {
        change(&mut w);
        assert_resized(&mut w, &dark, what, expected);
    }
    let text = "name = \"Roomy\"\n[pane]\ngap = 5\npadding_x = 9\npadding_y = 6\n[chrome]\ninset = 17\n";
    let roomy = Theme::from_file(text).0;
    let both = &[("p3", 33, 42), ("p4", 33, 42), ("p6", 61, 27)];
    assert_resized(&mut w, &roomy, "another theme", both);
}

#[test]
fn s253_preview_never_resizes_the_screen_or_reports_a_size() {
    let mut w = two_windows();
    let theme = Theme::dark();
    resized(&mut w, &theme);
    let id = w.layout.stored_focus().unwrap();
    w.on_pane_event(id, Event::Output(Bytes::from_static(b"\x1b[?2048h")));
    w.take_effects();
    let before = w.panes[&id].cells;
    w.switch_layout("scene").unwrap();
    let preview = geometry(&w, &theme, (10., 30.));
    w.set_geometry(preview);
    assert_eq!(before, w.panes[&id].cells);
    assert!(
        !w.take_effects()
            .iter()
            .any(|e| matches!(e, Effect::Resize { .. } | Effect::Input { .. } | Effect::Attach { .. }))
    );
}
