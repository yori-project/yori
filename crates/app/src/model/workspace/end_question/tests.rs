//! Closing a pane someone else watches: asked first, naming them, the
//! question following the listing, and its answers.

use super::super::super::commands::Command;
use super::super::super::layout::PaneId;
use super::super::super::machines::tests_support::fingerprint;
use super::super::tests::{T, connected, listed_again, started};
use super::super::{Asked, Effect, EndOutcome, Workspace};
use super::onlooker::{Onlooker, Who};
use crate::language::InEnglish as _;
use yori_client::{Member, MemberId, Person, PersonId, Role, TerminalId, TerminalState, Watcher};

/// A member of another person, as a daemon that checks ends lists them.
pub(in super::super) fn member(n: u8, name: &str, role: Role) -> Member {
    Member {
        id: MemberId::for_tests(u64::from(n)),
        name: name.into(),
        fingerprint: Some(fingerprint(n)),
        role,
        is_you: false,
        counted_as: Some(Watcher { id: PersonId::Member(fingerprint(n)), name: name.into() }),
        this_connection: false,
    }
}

pub(in super::super) fn kai() -> Member {
    member(7, "kai", Role::Editor)
}

pub(in super::super) fn sam() -> Member {
    member(8, "sam", Role::Viewer)
}

/// `m` as a question names them.
pub(in super::super) fn named(m: &Member) -> Onlooker {
    let id = m.counted_as.as_ref().map(|w| w.id);
    Onlooker { name: m.name.clone(), who: Who::Person, id }
}

/// This machine lists `terminal` watched by `watchers` (none but you
/// otherwise).
pub(in super::super) fn watched_by(w: &mut T, terminal: &TerminalId, watchers: &[Member]) {
    let mut sessions = listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| s.terminals.iter_mut()).filter(|t| &t.id == terminal) {
        t.watchers = watchers.to_vec();
    }
    Workspace::on_sessions(w, sessions);
}

/// One pane of a shared session, its terminal watched by kai.
pub(in super::super) fn one_watched() -> (T, PaneId, TerminalId) {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    let t = w.panes[&a].terminal.clone().unwrap();
    watched_by(&mut w, &t, &[kai()]);
    w.take_effects();
    (w, a, t)
}

/// The checked ends among `effects`: each end's number and whom it names.
pub(in super::super) fn ends(effects: &[Effect]) -> Vec<(u64, TerminalId, Vec<Onlooker>)> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::EndChecked { ending, terminal, others, .. } => Some((*ending, terminal.clone(), others.clone())),
            _ => None,
        })
        .collect()
}

fn removes(effects: &[Effect]) -> Vec<TerminalId> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Remove { terminal, .. } => Some(terminal.clone()),
            _ => None,
        })
        .collect()
}

fn text(w: &T) -> Option<String> {
    w.win().prompt.as_ref().map(|p| p.text.in_english())
}

#[test]
fn closing_a_watched_pane_asks_naming_them_and_cancel_changes_nothing() {
    let (mut w, a, _) = one_watched();
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(w.take_effects().is_empty(), "nothing is sent before the answer");
    let prompt = w.win().prompt.clone().unwrap();
    assert_eq!(prompt.text.in_english(), "kai is watching: end it for everyone?");
    assert_eq!(prompt.confirm.in_english(), "End for everyone");
    assert_eq!(prompt.pane, Some(a));
    assert!(matches!(prompt.action, Asked::EndWatched(_)));
    assert!(w.layout.tab_of(a).is_some(), "the pane stays while it asks");
    w.answer(false);
    assert_eq!(w.win().prompt, None);
    assert!(w.take_effects().is_empty());
    assert!(w.layout.tab_of(a).is_some());
}

#[test]
fn confirming_ends_it_first_naming_them_and_closes_and_removes_it_after() {
    let (mut w, a, t) = one_watched();
    w.run(Command::ClosePane, &[]).unwrap();
    w.answer(true);
    let effects = w.take_effects();
    let sent = ends(&effects);
    assert_eq!(sent.len(), 1, "{effects:?}");
    assert_eq!((sent[0].1.clone(), sent[0].2.clone()), (t.clone(), vec![named(&kai())]));
    assert!(removes(&effects).is_empty(), "removed only after its close");
    // Gone from the screen, its close held: the structure still has it,
    // and the pane keeps its attachment.
    assert!(w.layout.tab_of(a).is_none());
    assert!(w.panes.contains_key(&a));
    assert!(!effects.contains(&Effect::Detach { pane: a }));
    assert_eq!(w.local_sessions()[0].structure.tabs.len(), 1);
    w.on_end_checked(sent[0].0, EndOutcome::Ended);
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Detach { pane: a }), "{effects:?}");
    assert_eq!(removes(&effects), vec![t]);
    assert!(w.local_sessions()[0].structure.tabs.is_empty(), "closed once it ended");
}

#[test]
fn a_close_with_nobody_else_on_it_ends_first_naming_nobody() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    let t = w.panes[&a].terminal.clone().unwrap();
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    assert_eq!(w.win().prompt, None, "nobody to ask about");
    let effects = w.take_effects();
    let sent = ends(&effects);
    assert_eq!((sent[0].1.clone(), sent[0].2.clone()), (t.clone(), vec![]));
    assert!(w.layout.tab_of(a).is_none());
    // Refused, someone is on it: the pane comes back, asking about them.
    w.on_end_checked(sent[0].0, EndOutcome::Watched(vec![named(&kai())]));
    assert!(w.layout.tab_of(a).is_some(), "the pane is back");
    assert!(w.take_effects().iter().all(|e| !matches!(e, Effect::Detach { .. } | Effect::Remove { .. })));
    assert_eq!(text(&w).as_deref(), Some("kai is watching: end it for everyone?"));
    assert!(w.local_sessions()[0].structure.tabs.len() == 1, "nothing was closed");
}

#[test]
fn a_failed_end_brings_the_pane_back_saying_why() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    let (id, ..) = ends(&w.take_effects())[0].clone();
    w.on_end_checked(id, EndOutcome::Failed("studio isn't answering".into()));
    assert!(w.layout.tab_of(a).is_some());
    assert_eq!(
        w.panes[&a].refused.as_ref().map(|(why, _)| why.clone()).in_english().as_deref(),
        Some("studio isn't answering")
    );
    assert_eq!(w.win().prompt, None);
}

#[test]
fn an_end_done_whose_close_is_refused_removes_nothing_and_the_pane_comes_back() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    let (id, ..) = ends(&w.take_effects())[0].clone();
    w.refuse = Some("that pane was moved on desktop".into());
    w.on_end_checked(id, EndOutcome::Ended);
    let effects = w.take_effects();
    assert!(removes(&effects).is_empty(), "{effects:?}");
    let back = w.layout.all_panes();
    assert_eq!(back.len(), 1, "the pane is back");
    let why = w.panes[&back[0]].refused.as_ref().map(|(why, _)| why.clone());
    assert_eq!(why.in_english().as_deref(), Some("that pane was moved on desktop"));
    let _ = a;
}

#[test]
fn a_refusal_under_another_open_question_is_said_in_the_panes_bar() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    let (id, ..) = ends(&w.take_effects())[0].clone();
    w.run(Command::NewTab, &[]).unwrap();
    started(&mut w);
    w.run(Command::EndTerminal, &[]).unwrap();
    let asked = text(&w);
    w.on_end_checked(id, EndOutcome::Watched(vec![named(&kai())]));
    assert_eq!(text(&w), asked, "the open question stays");
    assert_eq!(
        w.panes[&a].refused.as_ref().map(|(why, _)| why.clone()).in_english().as_deref(),
        Some("kai is watching")
    );
}

#[test]
fn the_question_follows_who_is_on_it_and_goes_with_its_terminal() {
    let (mut w, _, t) = one_watched();
    w.run(Command::ClosePane, &[]).unwrap();
    watched_by(&mut w, &t, &[kai(), sam()]);
    assert_eq!(text(&w).as_deref(), Some("kai and sam are watching: end it for everyone?"));
    watched_by(&mut w, &t, &[]);
    assert_eq!(text(&w).as_deref(), Some("Nobody else is watching now: end it?"));
    assert_eq!(w.win().prompt.as_ref().unwrap().confirm.in_english(), "End");
    // Confirming now names nobody.
    w.answer(true);
    assert_eq!(ends(&w.take_effects())[0].2, vec![]);

    let (mut w, _, t) = one_watched();
    w.run(Command::ClosePane, &[]).unwrap();
    let mut sessions = listed_again(w.local_sessions());
    sessions[0]
        .terminals
        .iter_mut()
        .filter(|x| x.id == t)
        .for_each(|x| x.state = TerminalState::Exited { code: Some(0), ended_by: None });
    Workspace::on_sessions(&mut w, sessions);
    assert_eq!(w.win().prompt, None, "its terminal ended");
}

#[test]
fn a_question_is_dimmed_while_its_machine_isnt_answering() {
    let (mut w, a, _) = one_watched();
    w.run(Command::ClosePane, &[]).unwrap();
    w.on_unavailable("the daemon stopped".into());
    let dimmed = w.win().prompt.as_ref().and_then(|p| p.dimmed.clone());
    assert_eq!(dimmed.in_english().as_deref(), Some("not connected to the daemon"));
    w.answer(true);
    assert!(w.win().prompt.is_some(), "a dimmed confirm does nothing");
    assert!(ends(&w.take_effects()).is_empty());
    assert!(w.layout.tab_of(a).is_some());
}

#[test]
fn the_machine_answering_again_undims_the_confirm() {
    let (mut w, _, t) = one_watched();
    w.run(Command::ClosePane, &[]).unwrap();
    w.on_unavailable("the daemon stopped".into());
    assert!(w.win().prompt.as_ref().is_some_and(|p| p.dimmed.is_some()));
    w.on_connected();
    let again = listed_again(w.local_sessions());
    Workspace::on_sessions(&mut w, again);
    assert_eq!(w.win().prompt.as_ref().map(|p| p.dimmed.clone()), Some(None));
    w.answer(true);
    assert_eq!(ends(&w.take_effects())[0].1, t, "confirm ends it again");
}

#[test]
fn a_refused_end_of_a_tabs_only_pane_brings_the_tab_back_where_it_was_shown_and_asks_there() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    let tab = w.layout.tab_of(a).unwrap().id;
    w.run(Command::NewTab, &[]).unwrap();
    started(&mut w);
    let order: Vec<_> = w.layout.tabs().iter().map(|t| t.id).collect();
    w.take_effects();
    w.focus(a);
    w.run(Command::ClosePane, &[]).unwrap();
    let (id, ..) = ends(&w.take_effects())[0].clone();
    assert!(w.layout.tab(tab).is_none(), "its tab goes from the screen meanwhile");
    assert_ne!(w.layout.active().map(|t| t.id), Some(tab));
    w.on_end_checked(id, EndOutcome::Watched(vec![named(&kai())]));
    assert_eq!(w.layout.tab_of(a).map(|t| t.id), Some(tab), "back as the same tab");
    assert_eq!(w.layout.tabs().iter().map(|t| t.id).collect::<Vec<_>>(), order, "where it was");
    assert_eq!(w.layout.active().map(|t| t.id), Some(tab), "shown");
    assert_eq!(text(&w).as_deref(), Some("kai is watching: end it for everyone?"));
    assert_eq!(w.win().prompt.as_ref().and_then(|p| p.pane), Some(a));
}

#[test]
fn a_refusals_names_stay_until_the_next_listing() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    let (id, t, _) = ends(&w.take_effects())[0].clone();
    // The listing hasn't caught up with kai yet; the refusal names him.
    w.on_end_checked(id, EndOutcome::Watched(vec![named(&kai())]));
    w.rebuild();
    assert_eq!(text(&w).as_deref(), Some("kai is watching: end it for everyone?"));
    watched_by(&mut w, &t, &[kai(), sam()]);
    assert_eq!(text(&w).as_deref(), Some("kai and sam are watching: end it for everyone?"));
}

#[test]
fn enter_waits_for_a_raised_question_to_be_in_front_of_the_person() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    w.take_effects();
    w.focus(a);
    w.run(Command::ClosePane, &[]).unwrap();
    let (id, ..) = ends(&w.take_effects())[0].clone();
    w.focus(b);
    w.on_end_checked(id, EndOutcome::Watched(vec![named(&kai())]));
    assert!(w.win().prompt.is_some());
    w.answer_enter();
    assert!(w.win().prompt.is_some(), "its pane isn't focused: Enter waits");
    assert!(ends(&w.take_effects()).is_empty());
    w.focus(a);
    w.answer_enter();
    assert_eq!(w.win().prompt, None);
    assert_eq!(ends(&w.take_effects()).len(), 1);
}

#[test]
fn a_click_confirms_a_raised_question_wherever_the_focus_is() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    w.take_effects();
    w.focus(a);
    w.run(Command::ClosePane, &[]).unwrap();
    let (id, ..) = ends(&w.take_effects())[0].clone();
    w.focus(b);
    w.on_end_checked(id, EndOutcome::Watched(vec![named(&kai())]));
    w.answer(true);
    assert_eq!(ends(&w.take_effects())[0].2, vec![named(&kai())]);
}

#[test]
fn enter_after_more_people_came_marks_them_first() {
    let (mut w, _, t) = one_watched();
    w.run(Command::ClosePane, &[]).unwrap();
    watched_by(&mut w, &t, &[kai(), sam()]);
    w.answer_enter();
    assert_eq!(text(&w).as_deref(), Some("sam (new) and kai are watching: end it for everyone?"));
    assert!(ends(&w.take_effects()).is_empty(), "the first Enter only marks sam");
    w.answer_enter();
    assert_eq!(ends(&w.take_effects())[0].2, vec![named(&kai()), named(&sam())]);
    // A click confirms at once.
    let (mut w, _, t) = one_watched();
    w.run(Command::ClosePane, &[]).unwrap();
    watched_by(&mut w, &t, &[kai(), sam()]);
    w.answer(true);
    assert_eq!(ends(&w.take_effects()).len(), 1);
}

/// One pane of a session this app is an Editor of, its terminal started
/// by this person or not.
fn as_editor(started_by_you: bool) -> (T, PaneId, TerminalId) {
    let (mut w, a, t) = one_watched();
    let mut sessions = listed_again(w.local_sessions());
    sessions[0].role = Role::Editor;
    for x in sessions[0].terminals.iter_mut() {
        x.started_by =
            Some(Person { name: "me".into(), fingerprint: None, is_you: started_by_you, is_this_device: false });
    }
    Workspace::on_sessions(&mut w, sessions);
    w.take_effects();
    (w, a, t)
}

#[test]
fn an_editor_is_asked_about_their_own_terminal_and_leaves_anothers_running() {
    let (mut w, ..) = as_editor(true);
    w.run(Command::ClosePane, &[]).unwrap();
    assert_eq!(text(&w).as_deref(), Some("kai is watching: end it for everyone?"));
    let (mut w, a, t) = as_editor(false);
    watched_by(&mut w, &t, &[]);
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    assert_eq!(w.win().prompt, None);
    let effects = w.take_effects();
    assert!(ends(&effects).is_empty(), "no end it may not make: {effects:?}");
    assert!(effects.contains(&Effect::Detach { pane: a }));
}

#[test]
fn end_terminal_names_who_is_watching_and_asks_again_when_refused() {
    let (mut w, a, t) = one_watched();
    w.run(Command::EndTerminal, &[]).unwrap();
    let id = t.as_str().to_string();
    assert_eq!(text(&w), Some(format!("End `sh` in {id}? kai is watching: it ends for everyone.")));
    w.answer(true);
    let (end, terminal, others) = ends(&w.take_effects())[0].clone();
    assert_eq!((terminal, others), (t.clone(), vec![named(&kai())]));
    assert!(w.layout.tab_of(a).is_some(), "End terminal closes nothing");
    w.on_end_checked(end, EndOutcome::Watched(vec![named(&kai()), named(&sam())]));
    assert_eq!(text(&w), Some(format!("End `sh` in {id}? kai and sam are watching: it ends for everyone.")));
    // With nobody on it, its words are as before.
    watched_by(&mut w, &t, &[]);
    assert_eq!(text(&w), Some(format!("End `sh` in {id}? Its program is stopped.")));
}
