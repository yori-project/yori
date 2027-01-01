//! A close the last run didn't finish, at the next launch.

mod finishing;
mod first_tab;
mod refusals;
mod windows;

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
