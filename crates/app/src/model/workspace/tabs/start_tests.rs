//! A new session's start, heard after its session was listed and given
//! another tab from there.

use super::super::tests::{connected, started, terminal};
use super::*;
use std::collections::BTreeSet;

#[test]
fn a_new_sessions_group_is_drawn_once_when_a_tab_joins_it_before_its_start_is_heard() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    let machine = w.machines.local_id().clone();
    let first = w.new_session_in(machine.clone(), None, Run::Shell).unwrap();
    w.take_effects();
    let id = format!("term{}", first.0);
    // Its machine lists it before saying it started, and a tab is opened in it from that listing.
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    sessions.push(terminal(&id, TerminalState::Running));
    w.on_sessions(sessions);
    w.new_tab_in(Place::new(machine, SessionId::new(&id)), None, Run::Shell).unwrap();
    w.on_started(first, Ok(Started { session: SessionId::new(&id), terminal: TerminalId::new(&id) }));
    let tabs: Vec<TabId> = w.groups().into_iter().flat_map(|g| g.tabs).collect();
    let distinct: BTreeSet<&TabId> = tabs.iter().collect();
    assert_eq!(distinct.len(), tabs.len(), "each tab drawn once: {tabs:?}");
    assert_eq!(tabs.len(), 3, "the first session's tab and the new session's two: {tabs:?}");
}
