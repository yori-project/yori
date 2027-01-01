//! The closes of windows, and the windows closed panes were in.

use super::*;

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
