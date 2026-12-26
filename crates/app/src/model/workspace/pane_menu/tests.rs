use super::*;
use crate::model::workspace::tests::connected_one;

#[test]
fn the_pane_menu_keeps_its_terminal_or_no_longer_keeps_it() {
    let (mut w, pane) = connected_one();
    let keep_item = |w: &Workspace| {
        w.pane_menu_items()
            .into_iter()
            .find(|i| matches!(i.action, PaneMenuAction::Keep | PaneMenuAction::DontKeep))
            .map(|i| (i.action, i.dimmed, i.divided))
            .unwrap()
    };
    w.open_pane_menu(pane, (10.0, 10.0), None);
    assert_eq!(keep_item(&w), (PaneMenuAction::Keep, false, true));
    assert_eq!(PaneMenuAction::Keep.command(), Some(Command::KeepTerminal));
    let id = w.panes[&pane].terminal.clone().unwrap();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| s.terminals.iter_mut()).filter(|t| t.id == id) {
        t.keep = true;
    }
    w.on_sessions(sessions);
    assert_eq!(keep_item(&w), (PaneMenuAction::DontKeep, false, true));
    assert_eq!(PaneMenuAction::DontKeep.label().in_english(), "Don't keep terminal");
    // Ended: nothing to keep, and handover is also dimmed.
    w.on_pane_event(pane, yori_client::Event::Exited(Some(0)));
    assert_eq!(keep_item(&w), (PaneMenuAction::DontKeep, true, true));
    let handover = w.pane_menu_items().into_iter().find(|i| i.action == PaneMenuAction::Handover).unwrap();
    assert!(handover.dimmed);
}

#[test]
fn the_pane_menu_dims_what_would_do_nothing_and_lists_stop_echo_only_while_it_speaks() {
    let (mut w, pane) = connected_one();
    w.open_pane_menu(pane, (300.0, 200.0), None);
    let rows = |w: &Workspace| -> Vec<(String, bool)> {
        w.pane_menu_items().iter().map(|i| (i.name.in_english(), i.dimmed)).collect()
    };
    let owned = |rows: &[(&str, bool)]| -> Vec<(String, bool)> {
        rows.iter().map(|(name, dimmed)| (name.to_string(), *dimmed)).collect()
    };
    assert_eq!(
        rows(&w),
        owned(&[
            ("Copy", true),
            ("Paste", false),
            ("Create snippet", true),
            ("Echo", true),
            ("Split right", false),
            ("Split down", false),
            ("Fork conversation", false),
            ("Keep terminal", false),
            ("Hand over to another agent", true)
        ])
    );
    let items = w.pane_menu_items();
    assert_eq!(items[0].key, "⌘C");
    assert_eq!(items[4].key, "⌘D");
    assert!(items[3].divided && items[4].divided && !items[1].divided && !items[2].divided);

    // A dimmed row isn't picked: the menu stays.
    assert_eq!(w.pane_menu_pick(Some(0)), None);
    assert!(w.win().pane_menu.is_some());
    // The arrows skip the dimmed rows and wrap.
    w.pane_menu_step(1);
    assert_eq!(w.win().pane_menu.as_ref().unwrap().selected_index(&w.pane_menu_items()), Some(1));
    w.pane_menu_step(1);
    assert_eq!(w.win().pane_menu.as_ref().unwrap().selected_index(&w.pane_menu_items()), Some(4));
    w.pane_menu_step(-1);
    w.pane_menu_step(-1);
    assert_eq!(w.win().pane_menu.as_ref().unwrap().selected_index(&w.pane_menu_items()), Some(7));

    w.panes.get_mut(&pane).unwrap().screen.feed(b"some words");
    w.run(Command::SelectAll, &[]).unwrap();
    assert_eq!(rows(&w)[0], ("Copy".to_string(), false));
    assert_eq!(rows(&w)[2], ("Create snippet".to_string(), false));
    assert_eq!(w.pane_menu_pick(Some(3)), Some(PaneMenuAction::Echo));
    assert!(w.win().pane_menu.is_none());
    w.run(Command::EchoSelection, &[]).unwrap();
    w.open_pane_menu(pane, (300.0, 200.0), None);
    assert_eq!(rows(&w)[4], ("Stop echo".to_string(), false));
    assert_eq!(w.pane_menu_items()[4].key, "Esc");
    assert_eq!(w.pane_menu_pick(Some(4)), Some(PaneMenuAction::StopEcho));
}

#[test]
fn a_right_click_on_a_link_puts_copy_link_first_with_a_divider_under_it() {
    let (mut w, pane) = connected_one();
    w.open_pane_menu(pane, (10.0, 10.0), Some("https://example.com/a".into()));
    let items = w.pane_menu_items();
    let first: Vec<_> = items[..3].iter().map(|i| (i.name.in_english(), i.dimmed, i.divided)).collect();
    assert_eq!(
        first,
        [("Copy link", false, false), ("Copy", true, true), ("Paste", false, false)].map(|(name, dimmed, divided)| (
            name.to_string(),
            dimmed,
            divided
        ))
    );
    assert_eq!(items[0].key, "", "no key copies a link");
    assert_eq!(w.pane_menu_pick(Some(0)), Some(PaneMenuAction::CopyLink));
    assert_eq!(PaneMenuAction::CopyLink.command(), None);
    // Elsewhere, the menu is as it was.
    w.open_pane_menu(pane, (10.0, 10.0), None);
    assert_eq!(w.pane_menu_items()[0].action, PaneMenuAction::Copy);
}
