//! A tab's close asking once, its ends settled each alone, and a solo
//! session's close held until its terminal's end is done.

use super::super::super::commands::Command;
use super::super::super::layout::PaneId;
use super::super::super::machines::MachineId;
use super::super::end_question::tests::{ends, kai, named, sam, watched_by};
use super::super::tests::{T, connected, listed_again, started, started_as, structured};
use super::super::{Effect, EndOutcome, Workspace};
use super::{Endings, Refused};
use yori_client::{Person, Role, TerminalId};

/// A tab of three panes (a, b, c) of one shared session.
fn three_panes() -> (T, [PaneId; 3], [TerminalId; 3]) {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    w.run(Command::SplitDown, &[]).unwrap();
    let c = started(&mut w);
    let t = |w: &T, p: PaneId| w.panes[&p].terminal.clone().unwrap();
    let terminals = [t(&w, a), t(&w, b), t(&w, c)];
    w.take_effects();
    (w, [a, b, c], terminals)
}

fn text(w: &T) -> Option<String> {
    w.win().prompt.as_ref().map(|p| p.text.in_english())
}

#[test]
fn a_tab_with_two_watched_terminals_asks_once_and_confirm_ends_all_three() {
    let (mut w, [a, ..], [ta, tb, tc]) = three_panes();
    watched_by(&mut w, &ta, &[kai()]);
    watched_by(&mut w, &tb, &[kai()]);
    let tab = w.layout.tab_of(a).unwrap().id;
    w.take_effects();
    w.close_tab(tab).unwrap();
    assert_eq!(text(&w).as_deref(), Some("kai is watching 2 of this tab's terminals: end them for everyone?"));
    assert!(w.take_effects().is_empty());
    w.answer(false);
    assert_eq!(w.layout.tab(tab).map(|t| t.root.panes().len()), Some(3), "Cancel closes nothing");
    w.close_tab(tab).unwrap();
    w.answer(true);
    let sent = ends(&w.take_effects());
    let by: Vec<(TerminalId, usize)> = sent.iter().map(|(_, t, n)| (t.clone(), n.len())).collect();
    assert_eq!(by, [(ta, 1), (tb, 1), (tc, 0)]);
    assert!(w.layout.tab(tab).is_none(), "the tab goes from the screen at once");
}

#[test]
fn a_tabs_question_names_only_the_terminals_its_close_ends() {
    let (mut w, [a, ..], [ta, tb, tc]) = three_panes();
    // An Editor, of whose terminals ta was started by someone else: its
    // close leaves ta running, so kai on it isn't asked about.
    let mut sessions = listed_again(w.local_sessions());
    for s in &mut sessions {
        s.role = Role::Editor;
        for t in &mut s.terminals {
            t.started_by =
                Some(Person { name: "me".into(), fingerprint: None, is_you: t.id != ta, is_this_device: false });
        }
    }
    Workspace::on_sessions(&mut w, sessions);
    watched_by(&mut w, &ta, &[kai()]);
    watched_by(&mut w, &tb, &[kai()]);
    let tab = w.layout.tab_of(a).unwrap().id;
    w.take_effects();
    w.close_tab(tab).unwrap();
    assert_eq!(text(&w).as_deref(), Some("kai is watching 1 of this tab's terminals: end them for everyone?"));
    w.answer(true);
    let sent: Vec<TerminalId> = ends(&w.take_effects()).into_iter().map(|(_, t, _)| t).collect();
    assert_eq!(sent, [tb, tc]);
}

#[test]
fn refused_ends_of_a_tabs_close_are_asked_about_together() {
    let (mut w, [a, b, c], [ta, tb, _]) = three_panes();
    watched_by(&mut w, &ta, &[kai()]);
    let tab = w.layout.tab_of(a).unwrap().id;
    w.take_effects();
    w.close_tab(tab).unwrap();
    w.answer(true);
    let sent = ends(&w.take_effects());
    // Sam came to a and b meanwhile: both refused, c ended.
    w.on_end_checked(sent[0].0, EndOutcome::Watched(vec![named(&kai()), named(&sam())]));
    assert_eq!(w.win().prompt, None, "asked once every end has answered");
    w.on_end_checked(sent[1].0, EndOutcome::Watched(vec![named(&sam())]));
    w.on_end_checked(sent[2].0, EndOutcome::Ended);
    assert_eq!(text(&w).as_deref(), Some("kai and sam are watching 2 of this tab's terminals: end them for everyone?"));
    assert!(w.layout.tab_of(a).is_some() && w.layout.tab_of(b).is_some());
    assert!(w.layout.tab_of(c).is_none(), "the ended one's pane closed");
    w.answer(true);
    let again: Vec<TerminalId> = ends(&w.take_effects()).into_iter().map(|(_, t, _)| t).collect();
    assert_eq!(again, [ta, tb]);
}

#[test]
fn one_refused_end_of_a_tabs_close_asks_as_its_pane() {
    let (mut w, [a, ..], [ta, ..]) = three_panes();
    let tab = w.layout.tab_of(a).unwrap().id;
    w.close_tab(tab).unwrap();
    let sent = ends(&w.take_effects());
    assert_eq!(sent.len(), 3, "nobody else on any: no question");
    w.on_end_checked(sent[0].0, EndOutcome::Watched(vec![named(&kai())]));
    w.on_end_checked(sent[1].0, EndOutcome::Ended);
    w.on_end_checked(sent[2].0, EndOutcome::Ended);
    let prompt = w.win().prompt.clone().unwrap();
    assert_eq!(prompt.text.in_english(), "kai is watching: end it for everyone?");
    assert_eq!(prompt.pane, Some(a));
    let _ = ta;
}

#[test]
fn a_tab_not_shown_is_shown_before_it_asks() {
    let (mut w, [a, ..], [ta, ..]) = three_panes();
    watched_by(&mut w, &ta, &[kai()]);
    let tab = w.layout.tab_of(a).unwrap().id;
    w.run(Command::NewTab, &[]).unwrap();
    started(&mut w);
    assert_ne!(w.layout.active().map(|t| t.id), Some(tab));
    w.close_tab(tab).unwrap();
    assert_eq!(w.layout.active().map(|t| t.id), Some(tab));
    assert!(text(&w).is_some());
}

#[test]
fn a_solo_sessions_close_is_kept_only_once_its_terminal_has_ended() {
    let mut w = connected(None, vec![]);
    let a = started_as(&mut w, Some(false));
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started_as(&mut w, Some(false));
    let tb = w.panes[&b].terminal.clone().unwrap();
    w.take_effects();
    w.focus(b);
    w.run(Command::ClosePane, &[]).unwrap();
    let effects = w.take_effects();
    let sent = ends(&effects);
    assert!(!effects.iter().any(|e| matches!(e, Effect::Remove { .. })), "{effects:?}");
    assert!(w.layout.tab_of(b).is_none());
    // Refused: it comes back, as it was.
    w.on_end_checked(sent[0].0, EndOutcome::Watched(vec![named(&kai())]));
    assert!(w.layout.tab_of(b).is_some());
    w.answer(false);
    // Ended: kept closed, then removed.
    assert!(!w.still_closing());
    w.focus(b);
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(w.still_closing(), "quitting waits for the daemon's answer");
    let sent = ends(&w.take_effects());
    w.on_end_checked(sent[0].0, EndOutcome::Ended);
    let effects = w.take_effects();
    let removal = Effect::Remove { machine: w.machines.local_id().clone(), terminal: tb.clone() };
    assert!(effects.contains(&removal), "{effects:?}");
    assert!(w.layout.tab_of(b).is_none());
    assert!(w.layout.tab_of(a).is_some());
    // Until the daemon lists it no more: quitting before would leave it there.
    assert!(w.still_closing());
    let mut sessions = listed_again(w.local_sessions());
    for session in &mut sessions {
        session.terminals.retain(|t| t.id != tb);
    }
    w.on_sessions(sessions);
    assert!(!w.still_closing());
}

#[test]
fn a_terminal_that_cant_be_removed_is_no_longer_waited_for() {
    let mut w = connected(None, vec![]);
    let pane = started_as(&mut w, Some(false));
    let terminal = w.panes[&pane].terminal.clone().unwrap();
    w.take_effects();
    w.focus(pane);
    w.run(Command::ClosePane, &[]).unwrap();
    let sent = ends(&w.take_effects());
    w.on_end_checked(sent[0].0, EndOutcome::Ended);
    assert!(w.still_closing());
    let machine = w.machines.local_id().clone();
    w.on_not_removed(&machine, &TerminalId::new("another"));
    assert!(w.still_closing());
    w.on_not_removed(&machine, &terminal);
    assert!(!w.still_closing());
}

#[test]
fn leaving_a_session_drops_the_closes_it_was_waiting_for() {
    let (mut w, [_, b, _], _) = three_panes();
    let session = w.place_of_pane(b).unwrap().session.clone();
    w.focus(b);
    w.run(Command::ClosePane, &[]).unwrap();
    let sent = ends(&w.take_effects());
    w.on_end_checked(sent[0].0, EndOutcome::Ended);
    assert!(w.still_closing(), "its pane's close isn't answered yet");
    let machine = w.machines.local_id().clone();
    w.hide_tabs_of(&machine, Some(&session));
    assert!(!w.still_closing());
}

#[test]
fn a_tab_whose_panes_all_show_one_watched_terminal_asks_about_it() {
    let mut w = connected(None, vec![structured("pair", &["t1"], &[&["t1", "t1"]])]);
    let t = TerminalId::new("t1");
    watched_by(&mut w, &t, &[kai()]);
    let panes = w.layout.all_panes();
    assert_eq!(panes.len(), 2, "one terminal in two panes of a tab");
    let tab = w.layout.tab_of(panes[0]).unwrap().id;
    w.take_effects();
    w.close_tab(tab).unwrap();
    assert_eq!(text(&w).as_deref(), Some("kai is watching: end it for everyone?"));
    assert!(ends(&w.take_effects()).is_empty(), "nothing ends before the answer");
    w.answer(true);
    let sent: Vec<_> = ends(&w.take_effects()).into_iter().map(|(_, t, named)| (t, named)).collect();
    assert_eq!(sent, [(t, vec![named(&kai())])], "ended once, naming kai");
}

#[test]
fn a_terminal_in_two_panes_of_a_closing_tab_ends_once_and_a_refusal_brings_both_back() {
    let mut w = connected(None, vec![structured("pair", &["t1"], &[&["t1", "t1"]])]);
    let t = TerminalId::new("t1");
    let panes = w.layout.all_panes();
    let tab = w.layout.tab_of(panes[0]).unwrap().id;
    w.take_effects();
    w.close_tab(tab).unwrap();
    let sent = ends(&w.take_effects());
    assert_eq!(sent.len(), 1, "one end for the terminal: {sent:?}");
    assert!(panes.iter().all(|p| w.layout.tab_of(*p).is_none()), "both hidden");
    assert_eq!(w.local_sessions()[0].structure.tabs.len(), 1, "no close sent before the answer");
    // Refused: both come back as they were, in their tab, asked about once.
    w.on_end_checked(sent[0].0, EndOutcome::Watched(vec![named(&kai())]));
    assert!(panes.iter().all(|p| w.layout.tab_of(*p).map(|x| x.id) == Some(tab)), "both back");
    assert_eq!(text(&w).as_deref(), Some("kai is watching: end it for everyone?"));
    w.answer(true);
    let sent = ends(&w.take_effects());
    assert_eq!(
        sent.iter().map(|(_, t, n)| (t.clone(), n.clone())).collect::<Vec<_>>(),
        [(t.clone(), vec![named(&kai())])]
    );
    // Ended: both close, and the terminal is removed once.
    w.on_end_checked(sent[0].0, EndOutcome::Ended);
    let effects = w.take_effects();
    let removed = effects.iter().filter(|e| matches!(e, Effect::Remove { terminal, .. } if *terminal == t)).count();
    assert_eq!(removed, 1, "{effects:?}");
    assert!(w.local_sessions()[0].structure.tabs.is_empty());
}

#[test]
fn a_forgotten_machines_refused_ends_are_forgotten_with_it() {
    let (build, here) = (MachineId::new("build"), MachineId::new("here"));
    let refused = |machine: &MachineId, pane| Refused { batch: 1, machine: machine.clone(), pane, people: Vec::new() };
    let mut endings =
        Endings { refused: vec![refused(&build, PaneId(1)), refused(&here, PaneId(2))], ..Endings::default() };
    endings.forget_machine(&build);
    let left: Vec<PaneId> = endings.refused.iter().map(|r| r.pane).collect();
    assert_eq!(left, [PaneId(2)]);
}
