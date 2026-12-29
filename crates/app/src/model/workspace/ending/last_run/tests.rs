//! A close the last run didn't finish, at the next launch.

use super::super::super::super::commands::Command;
use super::super::super::super::layout::{PaneId, WindowId};
use super::super::super::super::machines::{MachineId, Reach};
use super::super::super::super::pane::Status;
use super::super::super::super::persist::Saved;
use super::super::super::end_question::tests::{ends, kai, named, watched_by};
use super::super::super::tabs::closing::CloseAs;
use super::super::super::tests::{
    T, connected, dialed, fp, listed_again, not_listed, started_as, terminal, with_machines,
};
use super::super::super::{Effect, EndOutcome};
use yori_client::{Session, TerminalId, TerminalState};

/// A tab of two panes, the second's close asked for and not answered.
struct Closing {
    w: T,
    kept: TerminalId,
    closed: TerminalId,
    ending: u64,
}

fn closing(shared: bool) -> Closing {
    closing_by(shared, |w, pane| w.close_pane(pane).unwrap())
}

/// The same, the second pane closed with its window, which leaves the first:
/// a tab of the same session in another window.
fn window_closing(shared: bool) -> Closing {
    closing_by(shared, |w, pane| w.close_panes(&[pane], &CloseAs::Window).unwrap())
}

fn closing_by(shared: bool, close: impl FnOnce(&mut T, PaneId)) -> Closing {
    let mut w = connected(None, vec![]);
    let kept = started_as(&mut w, Some(shared));
    w.run(Command::SplitRight, &[]).unwrap();
    let closed = started_as(&mut w, Some(shared));
    let terminal = |w: &T, pane| w.panes[&pane].terminal.clone().unwrap();
    let (kept, closed) = (terminal(&w, kept), terminal(&w, closed));
    let focused = w.layout.stored_focus().unwrap();
    close(&mut w, focused);
    let ending = ends(&w.take_effects())[0].0;
    Closing { w, kept, closed, ending }
}

/// The state as the app left it, through the text of the file it is kept in,
/// and the sessions their daemon lists after it.
fn left(w: &T) -> (Saved, Vec<Session>) {
    let text = serde_json::to_string(&w.saved()).unwrap();
    (serde_json::from_str(&text).unwrap(), listed_again(w.local_sessions()))
}

/// The next launch, this machine's daemon checking ends, with nothing listed
/// yet.
fn next_launch(saved: Saved) -> T {
    let mut w = not_listed(Some(saved));
    let here = here(&w);
    w.on_checks_ends(&here, true);
    w
}

fn relaunched(w: &T) -> T {
    let (saved, sessions) = left(w);
    let mut next = next_launch(saved);
    next.on_sessions(sessions);
    next
}

fn here(w: &T) -> MachineId {
    w.machines.local_id().clone()
}

fn drawn(w: &T) -> Vec<TerminalId> {
    let tabs = w.layout.tabs().iter();
    tabs.flat_map(|t| t.root.panes()).filter_map(|p| w.panes.get(&p)?.terminal.clone()).collect()
}

fn removes(effects: &[Effect]) -> Vec<TerminalId> {
    let removed = |e: &Effect| match e {
        Effect::Remove { terminal, .. } => Some(terminal.clone()),
        _ => None,
    };
    effects.iter().filter_map(removed).collect()
}

fn state(sessions: &mut [Session], terminal: &TerminalId, state: TerminalState) {
    let t = sessions.iter_mut().flat_map(|s| s.terminals.iter_mut()).find(|t| &t.id == terminal).unwrap();
    t.state = state;
}

#[test]
fn a_close_is_kept_from_when_it_is_asked_until_it_is_done() {
    for shared in [false, true] {
        let Closing { mut w, closed, ending, .. } = closing(shared);
        assert!(w.take_close_asked(), "saved at once");
        assert!(!w.take_close_asked());
        let kept: Vec<String> = w.saved().closing.into_iter().map(|c| c.terminal).collect();
        assert_eq!(kept, [closed.as_str()]);
        let machine = here(&w);
        w.exited(&machine, &closed);
        w.on_end_checked(ending, EndOutcome::Ended);
        assert_eq!(removes(&w.take_effects()), std::slice::from_ref(&closed));
        assert_eq!(w.saved().closing.len(), 1, "until its machine lists it no more");
        w.layout_changed = false;
        w.ended(&machine, &closed);
        assert!(w.saved().closing.is_empty() && w.layout_changed, "shared: {shared}");
    }
}

#[test]
fn a_close_refused_or_failed_isnt_kept() {
    let failed = || EndOutcome::Failed("no".into());
    for outcome in [EndOutcome::Watched(vec![named(&kai())]), failed(), EndOutcome::NotAnswered("gone".into())] {
        let Closing { mut w, ending, .. } = closing(true);
        w.on_end_checked(ending, outcome);
        assert!(w.saved().closing.is_empty());
        w.answer(false);
        assert!(w.saved().closing.is_empty());
    }
}

#[test]
fn a_question_cancelled_is_no_close() {
    let mut w = connected(None, vec![]);
    let pane = started_as(&mut w, Some(true));
    let terminal = w.panes[&pane].terminal.clone().unwrap();
    watched_by(&mut w, &terminal, &[kai()]);
    w.close_pane(pane).unwrap();
    assert!(w.win().prompt.is_some() && w.saved().closing.is_empty());
    w.answer(false);
    assert!(w.saved().closing.is_empty() && !w.take_close_asked());
}

#[test]
fn the_next_launch_ends_it_checked_naming_nobody_and_never_draws_it() {
    let Closing { w, kept, closed, .. } = closing(false);
    let (saved, sessions) = left(&w);
    let mut w = next_launch(saved);
    w.on_sessions(sessions);
    assert_eq!(drawn(&w), std::slice::from_ref(&kept));
    let effects = w.take_effects();
    let sent = ends(&effects);
    assert_eq!(sent.iter().map(|(_, t, n)| (t.clone(), n.len())).collect::<Vec<_>>(), [(closed.clone(), 0)]);
    let attached = |e: &Effect| matches!(e, Effect::Attach { terminal, .. } if terminal == &closed);
    assert!(!effects.iter().any(attached), "never even attached");
    assert_eq!(w.saved().closing.len(), 1, "until it is done");
    let machine = here(&w);
    w.exited(&machine, &closed);
    w.on_end_checked(sent[0].0, EndOutcome::Ended);
    assert_eq!(removes(&w.take_effects()), std::slice::from_ref(&closed));
    w.ended(&machine, &closed);
    assert_eq!(drawn(&w), [kept]);
    assert!(w.saved().closing.is_empty());
}

#[test]
fn someone_on_it_at_the_next_launch_brings_it_back_and_nothing_is_asked() {
    let Closing { w, kept, closed, .. } = closing(false);
    let mut w = relaunched(&w);
    let ending = ends(&w.take_effects())[0].0;
    w.on_end_checked(ending, EndOutcome::Watched(vec![named(&kai())]));
    assert_eq!(drawn(&w), [kept, closed]);
    assert!(w.win().prompt.is_none());
    let effects = w.take_effects();
    assert!(ends(&effects).is_empty() && removes(&effects).is_empty(), "{effects:?}");
    assert!(w.saved().closing.is_empty(), "it isn't tried again");
}

#[test]
fn an_end_that_fails_at_the_next_launch_brings_it_back_saying_why() {
    let Closing { w, closed, .. } = closing(false);
    let mut w = relaunched(&w);
    let ending = ends(&w.take_effects())[0].0;
    w.on_end_checked(ending, EndOutcome::Failed("you can't end it".into()));
    let pane = w.panes.values().find(|p| p.terminal.as_ref() == Some(&closed)).expect("it is back");
    assert_eq!(pane.refused.as_ref().unwrap().0, "you can't end it".into());
}

#[test]
fn a_machine_that_doesnt_answer_keeps_it_for_when_it_does() {
    let Closing { w, kept, closed, .. } = closing(false);
    let (saved, sessions) = left(&w);
    // A launch whose machine never lists anything, then another.
    let first = next_launch(saved);
    let (saved, _) = left(&first);
    assert_eq!(saved.closing.len(), 1);
    let mut w = next_launch(saved);
    w.on_sessions(sessions.clone());
    let ending = ends(&w.take_effects())[0].0;
    // It went before it answered: asked again once it lists again.
    w.on_end_checked(ending, EndOutcome::NotAnswered("the connection ended".into()));
    assert_eq!(drawn(&w), [kept]);
    assert!(ends(&w.take_effects()).is_empty());
    w.on_sessions(sessions);
    assert_eq!(ends(&w.take_effects())[0].1, closed);
}

#[test]
fn one_whose_holder_isnt_answering_waits_for_a_later_listing() {
    let Closing { w, kept, closed, .. } = closing(false);
    let (saved, mut sessions) = left(&w);
    let mut w = next_launch(saved);
    state(&mut sessions, &closed, TerminalState::Unreachable);
    w.on_sessions(sessions.clone());
    assert_eq!((drawn(&w), ends(&w.take_effects())), (vec![kept], vec![]));
    state(&mut sessions, &closed, TerminalState::Running);
    w.on_sessions(sessions);
    assert_eq!(ends(&w.take_effects()).len(), 1);
}

#[test]
fn one_that_ended_since_goes_without_an_end() {
    for shared in [false, true] {
        let Closing { w, kept, closed, .. } = closing(shared);
        let (saved, mut sessions) = left(&w);
        let mut w = next_launch(saved);
        state(&mut sessions, &closed, TerminalState::Exited { code: Some(0), ended_by: None });
        w.on_sessions(sessions);
        let effects = w.take_effects();
        assert_eq!((ends(&effects).len(), removes(&effects)), (0, vec![closed]));
        assert_eq!(drawn(&w), [kept]);
    }
}

#[test]
fn one_that_is_gone_is_forgotten() {
    let Closing { w, kept, closed, .. } = closing(false);
    let (saved, mut sessions) = left(&w);
    sessions.iter_mut().for_each(|s| s.terminals.retain(|t| t.id != closed));
    let mut w = next_launch(saved);
    w.on_sessions(sessions);
    let effects = w.take_effects();
    assert!(ends(&effects).is_empty() && removes(&effects).is_empty());
    assert_eq!((drawn(&w), w.saved().closing.len()), (vec![kept], 0));
}

#[test]
fn another_terminal_in_its_place_or_of_its_name_isnt_touched() {
    let Closing { w, closed, .. } = closing(false);
    let (saved, sessions) = left(&w);
    let other = TerminalId::new("another");
    // Its pane shows another terminal now, which has its name.
    let text = serde_json::to_string(&saved.layouts).unwrap().replace(closed.as_str(), other.as_str());
    let layouts = serde_json::from_str(&text).unwrap();
    let mut swapped = sessions.clone();
    let mut new = sessions[0].terminals.iter().find(|t| t.id == closed).unwrap().clone();
    new.id = other.clone();
    swapped[0].terminals.push(new);
    let mut w = next_launch(Saved { layouts, ..saved });
    w.on_sessions(swapped);
    let effects = w.take_effects();
    assert!(ends(&effects).is_empty() && removes(&effects).is_empty(), "{effects:?}");
    assert!(drawn(&w).contains(&other));
    assert!(w.saved().closing.is_empty());
}

#[test]
fn one_shown_in_another_pane_since_only_closes_its_own() {
    let Closing { w, kept, closed, .. } = closing(true);
    let (saved, mut sessions) = left(&w);
    let pane = yori_client::Node::Pane { id: yori_client::PaneId::fresh(), terminal: closed.clone() };
    sessions[0].structure.tabs.push(yori_client::Tab { id: yori_client::TabId::fresh(), root: pane });
    let mut w = next_launch(saved);
    w.on_sessions(sessions);
    let effects = w.take_effects();
    assert!(ends(&effects).is_empty() && removes(&effects).is_empty(), "{effects:?}");
    assert_eq!(drawn(&w), [kept, closed]);
}

#[test]
fn a_daemon_that_cant_check_an_end_is_sent_none() {
    let Closing { w, kept, closed, .. } = closing(false);
    let (saved, sessions) = left(&w);
    let mut w = not_listed(Some(saved));
    w.on_sessions(sessions);
    assert!(ends(&w.take_effects()).is_empty());
    assert_eq!(drawn(&w), [kept, closed]);
}

#[test]
fn one_that_comes_back_is_in_the_window_it_was_in() {
    let mut w = connected(None, vec![]);
    started_as(&mut w, Some(false));
    w.run(Command::NewSession, &[]).unwrap();
    let closed = started_as(&mut w, Some(false));
    let behind = w.layout.current();
    w.new_window().unwrap();
    started_as(&mut w, Some(false));
    w.enter(behind);
    w.close_pane(closed).unwrap();
    let front = *w.layout.windows().iter().find(|x| **x != behind).unwrap();
    w.enter(front);
    let terminal = w.panes[&closed].terminal.clone().unwrap();
    let mut w = relaunched(&w);
    assert_eq!(w.layout.current(), front);
    let ending = ends(&w.take_effects())[0].0;
    w.on_end_checked(ending, EndOutcome::Watched(vec![named(&kai())]));
    let pane = w.panes.values().find(|p| p.terminal.as_ref() == Some(&terminal)).expect("it is back");
    assert!(!matches!(pane.status, Status::Failed(_)));
    let tab = w.layout.tab_of(pane.id).unwrap().id;
    assert_eq!(w.layout.window_of(tab), Some(behind));
    assert_eq!(w.layout.current(), front, "the person stays where they are");
}

#[test]
fn a_tab_closed_whole_stays_away_while_its_ends_are_answered_one_by_one() {
    let mut w = connected(None, vec![]);
    started_as(&mut w, Some(false));
    w.run(Command::NewSession, &[]).unwrap();
    let first = started_as(&mut w, Some(false));
    w.run(Command::SplitRight, &[]).unwrap();
    started_as(&mut w, Some(false));
    let tab = w.layout.tab_of(first).unwrap().id;
    w.close_tab(tab).unwrap();
    let mut w = relaunched(&w);
    let effects = w.take_effects();
    let attaches = effects.iter().filter(|e| matches!(e, Effect::Attach { .. })).count();
    assert_eq!((ends(&effects).len(), attaches, drawn(&w).len()), (2, 1, 1), "{effects:?}");
    let first = ends(&effects)[0].0;
    w.on_end_checked(first, EndOutcome::Ended);
    assert_eq!(drawn(&w).len(), 1);
}

#[test]
fn a_windows_close_that_cant_end_its_terminal_leaves_it_running_and_the_pane_closed() {
    for outcome in [EndOutcome::Watched(vec![named(&kai())]), EndOutcome::Failed("no".into())] {
        let Closing { w, kept, .. } = window_closing(false);
        let mut w = relaunched(&w);
        let ending = ends(&w.take_effects())[0].0;
        w.on_end_checked(ending, outcome);
        assert_eq!(drawn(&w), std::slice::from_ref(&kept));
        let effects = w.take_effects();
        assert!(ends(&effects).is_empty() && removes(&effects).is_empty(), "{effects:?}");
        assert!(w.win().prompt.is_none() && w.saved().closing.is_empty());
        // Closed for good, not only hidden.
        assert_eq!(drawn(&relaunched(&w)), std::slice::from_ref(&kept));
    }
}

/// The last pane of a shared session whose terminal goes on, its close asked
/// for and not answered when the last run stopped: the next launch finishes
/// it, whether or not its machine had closed the pane already, and this
/// device gives the emptied session no layout of its own back.
#[test]
fn a_windows_close_of_a_shared_sessions_last_pane_stays_done_when_finished_later() {
    for closed_there in [false, true] {
        let mut w = connected(None, vec![]);
        let pane = started_as(&mut w, Some(true));
        w.take_effects();
        w.close_panes(&[pane], &CloseAs::Window).unwrap();
        let (saved, mut sessions) = left(&w);
        if closed_there {
            sessions[0].structure.tabs.clear();
        }
        let mut w = next_launch(saved);
        w.on_sessions(sessions);
        w.take_effects();
        let listed = listed_again(w.local_sessions());
        let shared = listed.iter().find(|s| s.shared).unwrap();
        assert!(shared.structure.tabs.is_empty(), "closed there already: {closed_there}");
        assert!(w.saved().layouts.iter().all(|l| l.session != shared.id.as_str()), "{closed_there}");
        assert!(w.saved().closing.is_empty(), "{closed_there}");
        w.on_sessions(listed);
        assert!(drawn(&w).is_empty(), "closed there already: {closed_there}");
    }
}

#[test]
fn a_windows_close_where_no_end_can_be_checked_only_closes_the_pane() {
    let Closing { w, kept, .. } = window_closing(false);
    let (saved, sessions) = left(&w);
    let mut w = not_listed(Some(saved));
    w.on_sessions(sessions);
    let effects = w.take_effects();
    assert!(ends(&effects).is_empty() && removes(&effects).is_empty(), "{effects:?}");
    assert_eq!(drawn(&w), [kept]);
    assert!(w.saved().closing.is_empty());
}

#[test]
fn a_windows_close_not_answered_is_still_one_at_a_later_launch() {
    let mut w = connected(None, vec![]);
    let kept = started_as(&mut w, Some(false));
    let kept = w.panes[&kept].terminal.clone().unwrap();
    w.new_window().unwrap();
    started_as(&mut w, Some(false));
    let second = w.layout.current();
    w.close_window_now(second).unwrap();
    let mut w = relaunched(&w);
    let ending = ends(&w.take_effects())[0].0;
    w.on_end_checked(ending, EndOutcome::NotAnswered("the connection ended".into()));
    let mut w = relaunched(&w);
    let ending = ends(&w.take_effects())[0].0;
    w.on_end_checked(ending, EndOutcome::Watched(vec![named(&kai())]));
    assert_eq!(drawn(&w), [kept]);
}

#[test]
fn a_close_saved_without_what_a_refusal_does_brings_its_pane_back() {
    let Closing { w, kept, closed, .. } = window_closing(false);
    let (saved, sessions) = left(&w);
    let mut text = serde_json::to_value(&saved).unwrap();
    assert_eq!(text["closing"][0].as_object_mut().unwrap().remove("keeps_running"), Some(true.into()));
    let mut w = next_launch(serde_json::from_value(text).unwrap());
    w.on_sessions(sessions);
    let ending = ends(&w.take_effects())[0].0;
    w.on_end_checked(ending, EndOutcome::Watched(vec![named(&kai())]));
    assert_eq!(drawn(&w), [kept, closed]);
}

#[test]
fn a_running_terminal_others_can_use_is_never_ended_at_a_later_launch() {
    let sent_none = |w: &mut T| {
        let effects = w.take_effects();
        assert!(ends(&effects).is_empty() && removes(&effects).is_empty(), "{effects:?}");
        assert!(w.win().prompt.is_none() && w.saved().closing.is_empty());
    };
    let Closing { w, kept, closed, .. } = closing(true);
    let mut w = relaunched(&w);
    sent_none(&mut w);
    assert_eq!(drawn(&w), [kept, closed], "a pane's close brings it back");
    let Closing { w, kept, .. } = window_closing(true);
    let mut w = relaunched(&w);
    sent_none(&mut w);
    assert_eq!(drawn(&w), [kept], "a window's leaves it running");
}

#[test]
fn a_pane_that_shows_another_terminal_isnt_hidden_while_the_closed_one_cant_be_reached() {
    let Closing { w, kept, closed, .. } = closing(false);
    let (saved, mut sessions) = left(&w);
    let other = TerminalId::new("another");
    let text = serde_json::to_string(&saved.layouts).unwrap().replace(closed.as_str(), other.as_str());
    let layouts = serde_json::from_str(&text).unwrap();
    let mut new = sessions[0].terminals.iter().find(|t| t.id == closed).unwrap().clone();
    new.id = other.clone();
    sessions[0].terminals.push(new);
    state(&mut sessions, &closed, TerminalState::Unreachable);
    let mut w = next_launch(Saved { layouts, ..saved });
    w.on_sessions(sessions);
    assert!(drawn(&w).starts_with(&[kept, other]), "{:?}", drawn(&w));
    assert!(w.saved().closing.is_empty());
}

/// A tab in one window, and the only one of a second, in front, whose close
/// is asked for and not answered; and the second window.
fn windows_only_tab_closing() -> (T, TerminalId, WindowId) {
    let mut w = connected(None, vec![]);
    started_as(&mut w, Some(false));
    w.new_window().unwrap();
    let pane = started_as(&mut w, Some(false));
    let closed = w.panes[&pane].terminal.clone().unwrap();
    let second = w.layout.current();
    w.close_pane(pane).unwrap();
    (w, closed, second)
}

#[test]
fn a_window_whose_only_tab_is_closing_is_kept_until_that_is_settled() {
    let (w, closed, second) = windows_only_tab_closing();
    for refused in [true, false] {
        let (saved, sessions) = left(&w);
        // Saved again by a launch that never heard from the machine.
        let mut w = next_launch(left(&next_launch(saved)).0);
        w.on_sessions(sessions);
        assert!(w.layout.windows().contains(&second), "while its end isn't answered");
        assert_eq!(w.saved().windows.len(), 2);
        let ending = ends(&w.take_effects())[0].0;
        if refused {
            w.on_end_checked(ending, EndOutcome::Watched(vec![named(&kai())]));
            let pane = w.panes.values().find(|p| p.terminal.as_ref() == Some(&closed)).expect("it is back");
            assert_eq!(w.layout.window_of_pane(pane.id), Some(second));
        } else {
            w.on_end_checked(ending, EndOutcome::Ended);
            assert!(!w.layout.windows().contains(&second), "closed with its last tab");
        }
    }
}

#[test]
fn a_launch_whose_last_unanswered_end_is_of_a_machine_let_go_opens_its_first_tab() {
    let far = || Session { shared: false, ..terminal("far", TerminalState::Running) };
    let (mut w, build, _) = with_machines();
    let machines = |w: &mut T, listed: Vec<yori_client::Machine>| {
        w.on_this_machine(MachineId::of(&fp(1)), "laptop".into());
        w.on_machines(listed);
    };
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(5)));
    w.on_checks_ends(&build, true);
    w.on_machine_sessions(&build, vec![far()]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    w.close_pane(pane).unwrap();
    let mut w = next_launch(left(&w).0);
    machines(&mut w, vec![dialed("build", 3, yori_client::Gives::Owner)]);
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(5)));
    w.on_checks_ends(&build, true);
    w.on_machine_sessions(&build, vec![far()]);
    w.on_sessions(Vec::new());
    let effects = w.take_effects();
    assert_eq!((ends(&effects).len(), starts(&effects)), (1, false), "{effects:?}");
    machines(&mut w, Vec::new());
    assert!(starts(&w.take_effects()));
}

/// A launch that finishes the close of the only tab, up to its end's answer.
fn only_tab_closing() -> (T, TerminalId, u64) {
    let mut w = connected(None, vec![]);
    let pane = started_as(&mut w, Some(false));
    let closed = w.panes[&pane].terminal.clone().unwrap();
    w.close_pane(pane).unwrap();
    let mut w = relaunched(&w);
    let effects = w.take_effects();
    assert!(!starts(&effects), "not while the only tab may be back: {effects:?}");
    (w, closed, ends(&effects)[0].0)
}

fn starts(effects: &[Effect]) -> bool {
    effects.iter().any(|e| matches!(e, Effect::Start { .. }))
}

#[test]
fn the_only_tab_back_after_a_refusal_has_no_new_one_beside_it() {
    let (mut w, closed, ending) = only_tab_closing();
    w.on_end_checked(ending, EndOutcome::Watched(vec![named(&kai())]));
    assert!(!starts(&w.take_effects()));
    assert_eq!((drawn(&w), w.layout.tabs().len()), (vec![closed], 1));
}

#[test]
fn with_the_only_tab_closed_a_new_one_opens_once_its_end_is_answered() {
    for outcome in [EndOutcome::Ended, EndOutcome::NotAnswered("the connection ended".into())] {
        let (mut w, _, ending) = only_tab_closing();
        w.on_end_checked(ending, outcome);
        assert!(starts(&w.take_effects()));
        assert_eq!(w.layout.tabs().len(), 1);
    }
}
