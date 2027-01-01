use super::super::tests::{T, connected};
use super::*;
use crate::model::commands::Command;
use crate::model::machines::MachineId;

/// Connected, in a window `width` wide, the floating theme's margins
/// (one inset less 4 px at the sidebar's side, one at the other).
fn window(width: f32) -> T {
    let mut w = connected(None, vec![]);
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

#[test]
fn a_machine_far_down_shown_from_the_rail_is_scrolled_to_within_the_rows_and_height_it_opens_with() {
    use super::super::tests::terminal;
    use crate::model::blocks::MACHINES;
    use yori_client::TerminalState;
    let sessions = |name: &str, n: usize| {
        (0..n).map(|i| terminal(&format!("{name}{i}"), TerminalState::Running)).collect::<Vec<_>>()
    };
    // Over a view of rows under its own, it goes to the top; with fewer,
    // as far as the rows and the sidebar's height allow.
    for (under, at_the_top) in [(60, true), (4, false)] {
        let mut w = connected(None, sessions("job", 40));
        let machines: Vec<_> = (3..6).map(machine).collect();
        let last = MachineId::of(&machines[2].fingerprint);
        w.on_machines(machines);
        w.on_machine_sessions(&last, sessions("far", under));
        // Showing it unfolds it, so the rows are higher than they were.
        w.machines.collapsed.insert(last.clone());
        w.set_window((560.0, 400.0), None);
        assert_eq!(w.sidebar_shown(), ShownSidebar::Rail);
        w.reveal_machine(&last);
        assert_eq!(w.sidebar_shown(), ShownSidebar::Full(200.0), "opened in a window too narrow for it");
        let (rows, total) = crate::model::sidebar::rows(&w);
        let row = crate::model::sidebar::scroll_to(&rows, &last).unwrap();
        let most = total - w.places().spot(MACHINES).unwrap().content.h;
        assert_eq!(row < most, at_the_top);
        assert_eq!(w.win().scroll_of("machines"), row.min(most), "before any frame is drawn");
    }
}

fn machine(n: u8) -> yori_client::Machine {
    yori_client::Machine {
        name: format!("machine-{n}"),
        fingerprint: crate::model::machines::tests_support::fingerprint(n),
        addresses: vec!["192.0.2.7:4710".into()],
        gives: yori_client::Gives::Owner,
        ssh: None,
        last_seen: None,
        let_in: vec![],
        relay: None,
        is_sandbox: false,
    }
}
