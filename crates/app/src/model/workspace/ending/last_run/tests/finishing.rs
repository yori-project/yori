//! What the next launch does with a close, as its terminal is listed now.

use super::*;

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
