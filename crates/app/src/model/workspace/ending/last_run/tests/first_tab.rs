//! The tab a launch opens when the last run's closes leave none.

use super::*;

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
