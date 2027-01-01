//! What is typed, pasted, run or said reaches a terminal on screen or none.

mod unseen;

use super::super::effect::Effect;
use super::super::paste::{PASTE_END, PASTE_PIECE};
use super::super::tests::{T, bracketed, connected, driving, geometry, inputs, started};
use crate::model::blocks::{Block, Folded, Holds, Length, Node, WithoutRoom};
use crate::model::commands::Command;
use crate::model::layout::PaneId;

/// Panes that fold where they have no room, beside a list that keeps its own.
fn folding() -> Node {
    let panes = Node {
        least: 400.0,
        without_room: WithoutRoom::Fold,
        folded: Folded { size: 44.0, ..Folded::default() },
        ..Node::new("panes", Holds::Block(Block::Panes))
    };
    let list = Node { size: Length::Fixed(300.0), least: 300.0, ..Node::new("list", Holds::Block(Block::Machines)) };
    Node::new("row", Holds::Row(vec![list, panes]))
}

/// A driving pane in a window whose panes have room at 1000 px and fold at 500.
fn in_a_folding_window() -> (T, PaneId) {
    let mut w = connected(None, vec![]);
    let pane = driving(&mut w);
    w.layouts.yoris = folding().into();
    w.set_window((1000.0, 800.0), None);
    w.take_effects();
    assert_eq!(w.keyboard_pane(), Some(pane));
    (w, pane)
}

fn fold(w: &mut T) {
    w.set_window((500.0, 800.0), None);
}

#[test]
fn a_pane_nobody_sees_has_the_focus_still_and_no_keyboard() {
    let (mut w, pane) = in_a_folding_window();
    fold(&mut w);
    assert_eq!((w.layout.stored_focus(), w.keyboard_pane()), (Some(pane), None));
    assert!(w.shown_panes().is_empty() && w.viewed_panes().is_empty() && !w.is_shown(pane));
    assert_eq!(w.looked_at(), None);
    w.set_window((1000.0, 800.0), None);
    assert_eq!(w.keyboard_pane(), Some(pane));
}

#[test]
fn nothing_typed_run_or_pasted_reaches_a_pane_that_is_folded() {
    let (mut w, pane) = in_a_folding_window();
    fold(&mut w);
    assert_eq!(w.type_bytes(b"x".to_vec()), None);
    assert!(!w.keys_to(pane, b"\x1b[A".to_vec()));
    assert!(!w.paste_to(pane, b"pasted".to_vec()));
    assert!(w.send_command(pane, "make").is_err());
    let _ = w.send_keys(b"\x01");
    // Nobody drives it: the first key would take it.
    w.panes.get_mut(&pane).unwrap().presence.driver = None;
    assert!(!w.typed_while_not_driving(pane, b"x".to_vec()));
    assert!(!w.paste_to(pane, b"pasted".to_vec()));
    assert_eq!(inputs(&w.take_effects(), pane), Vec::<Vec<u8>>::new());
}

#[test]
fn a_paste_whose_pane_is_folded_midway_is_ended_and_the_rest_dropped() {
    let (mut w, pane) = in_a_folding_window();
    assert!(w.paste_to(pane, bracketed(10 * PASTE_PIECE)));
    w.take_effects();
    fold(&mut w);
    w.pump_paste();
    assert!(!w.is_pasting());
    assert_eq!(inputs(&w.take_effects(), pane), [PASTE_END]);
}

#[test]
fn a_pane_asked_for_before_the_window_changed_is_typed_into_no_more() {
    let (mut w, pane) = in_a_folding_window();
    let shown = w.shown_pane(pane).unwrap();
    assert!(w.type_into(&shown, b"a".to_vec()));
    w.set_window((1001.0, 800.0), None);
    assert!(!w.type_into(&shown, b"b".to_vec()), "though it is on screen still");
    assert_eq!(inputs(&w.take_effects(), pane), [b"a"]);
}

#[test]
fn a_pane_behind_another_tab_or_a_zoomed_one_takes_nothing() {
    let mut w = connected(None, vec![]);
    let behind = driving(&mut w);
    w.run(Command::NewTab, &[]).unwrap();
    let shown = started(&mut w);
    assert_ne!(w.layout.tab_of(behind).map(|t| t.id), w.layout.tab_of(shown).map(|t| t.id));
    w.take_effects();
    assert!(w.shown_pane(behind).is_none() && w.shown_pane(shown).is_some());
    assert!(!w.paste_to(behind, b"pasted".to_vec()));
    assert_eq!(inputs(&w.take_effects(), behind), Vec::<Vec<u8>>::new());
}

#[test]
fn a_programs_own_questions_are_answered_on_screen_or_not() {
    let (mut w, pane) = in_a_folding_window();
    fold(&mut w);
    w.report_to(pane, b"\x1b[0n".to_vec());
    assert_eq!(inputs(&w.take_effects(), pane), [b"\x1b[0n"]);
}

/// The window measured with a place for panes, or none.
fn measured(w: &mut T, place: bool) -> Vec<Effect> {
    let mut g = geometry();
    g.pane_area = g.pane_area.filter(|_| place);
    w.set_geometry(g);
    w.take_effects()
}

#[test]
fn a_terminal_with_no_place_keeps_its_size_and_isnt_attached_until_it_has_one() {
    let mut w = connected(None, vec![]);
    let pane = driving(&mut w);
    w.panes.get_mut(&pane).unwrap().presence.lead = true;
    measured(&mut w, false);
    measured(&mut w, true);
    let size = w.panes[&pane].cells;
    let sizes = |effects: &[Effect]| {
        effects.iter().filter(|e| matches!(e, Effect::Resize { pane: p, .. } if *p == pane)).count()
    };
    assert_eq!(sizes(&measured(&mut w, false)), 0);
    assert_eq!(w.panes[&pane].cells, size);
    assert_eq!(sizes(&measured(&mut w, true)), 0, "it is as large as it was");
    // One whose session starts meanwhile waits.
    measured(&mut w, false);
    w.run(Command::NewTab, &[]).unwrap();
    let attaches = |effects: &[Effect]| effects.iter().filter(|e| matches!(e, Effect::Attach { .. })).count();
    let (later, effects) = super::super::tests::start_answered(&mut w, None);
    assert_eq!((attaches(&effects), w.panes[&later].attach_sent), (0, false));
    let effects = measured(&mut w, true);
    assert_eq!((attaches(&effects), w.panes[&later].attach_sent), (1, true));
}
