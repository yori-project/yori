use super::super::tests::{T, connected};
use super::*;
use crate::model::commands::Command;

/// Connected, in a window `width` wide, the floating theme's margins
/// (one inset less 4 px at the sidebar's side, one at the other).
fn window(width: f32) -> T {
    let mut w = connected(None, vec![]);
    w.content_margins = 16.0;
    w.set_window((width, 800.0), None);
    w
}

#[test]
fn a_narrow_window_shrinks_the_sidebar_to_keep_the_panes_392_px_then_brings_back_the_chosen_width() {
    let mut w = window(1200.0);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Full(260.0), "the chosen width, with room for it");
    w.set_window((640.0, 800.0), None);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Full(232.0), "640 − 16 − 392");
    w.set_window((608.0, 800.0), None);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Full(200.0), "down to its least");
    assert_eq!(w.win().sidebar_width, 260.0, "the choice kept");
    assert_eq!(w.saved().window.sidebar_width, 260.0, "and saved: never written over");
    w.set_window((1200.0, 800.0), None);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Full(260.0), "widened, the chosen width again");
}

#[test]
fn narrower_than_its_least_beside_392_px_the_sidebar_falls_back_to_the_rail() {
    let mut w = window(607.0);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Rail);
    assert!(w.win().sidebar_visible && w.saved().window.sidebar_visible, "the person's choice is still the sidebar");
    w.set_window((700.0, 800.0), None);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Full(260.0), "700 − 16 − 392 leaves room for 260");
}

#[test]
fn the_rail_chosen_stays_the_rail_at_any_width() {
    let mut w = window(1440.0);
    w.run(Command::ToggleSidebar, &[]).unwrap();
    assert_eq!(w.sidebar_shown(), ShownSidebar::Rail);
    assert!(!w.saved().window.sidebar_visible);
    w.set_window((2000.0, 800.0), None);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Rail);
    w.run(Command::ToggleSidebar, &[]).unwrap();
    assert_eq!(w.sidebar_shown(), ShownSidebar::Full(260.0));
}

#[test]
fn asked_for_in_a_window_too_narrow_the_sidebar_shows_at_its_least_until_closed_or_the_window_has_room() {
    let mut w = window(560.0);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Rail);
    w.run(Command::ToggleSidebar, &[]).unwrap();
    assert_eq!(w.sidebar_shown(), ShownSidebar::Full(200.0), "⌘B shows it anyway");
    w.run(Command::ToggleSidebar, &[]).unwrap();
    assert_eq!(w.sidebar_shown(), ShownSidebar::Rail, "and closes it");
    assert!(!w.win().sidebar_visible);
    w.run(Command::ToggleSidebar, &[]).unwrap();
    assert_eq!(w.sidebar_shown(), ShownSidebar::Full(200.0));
    // A window with room for it ends the ask: narrowed again, the rail.
    w.set_window((900.0, 800.0), None);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Full(260.0));
    w.set_window((560.0, 800.0), None);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Rail);
    // A rail machine's click asks for it too.
    let local = w.machines.local_id().clone();
    w.reveal_machine(&local);
    assert_eq!(w.sidebar_shown(), ShownSidebar::Full(200.0));
}
