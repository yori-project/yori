//! An agent in a pane that something in the window covers.

use super::super::layouts::tests::show;
use super::super::tests::started;
use super::tests::{agent, agent_tabs, ring, tab_of};
use super::*;
use crate::model::commands::Command;
use yori_client::AgentState::{Done, Working};

/// The right half of the panes is under a list.
const RIGHT_COVERED: &str = r#"{ "format": 1, "root": { "type": "panes", "floats": [
    { "type": "machines", "at": "right", "width": { "share": 0.5 }, "height": { "share": 1 } }
] } }"#;

#[test]
fn an_agent_under_a_float_marks_its_tab_until_it_can_be_seen() {
    let (mut w, a, b) = agent_tabs(AgentRepeat::UntilSeen);
    w.run(Command::SplitRight, &[]).unwrap();
    let right = started(&mut w);
    show(&mut w, RIGHT_COVERED);
    assert_eq!(w.viewed_panes(), [b], "{a:?} is in the tab behind, {right:?} under the list");
    ring(&mut w, b);
    assert!(!w.tab_bell(tab_of(&w, b)));
    ring(&mut w, right);
    agent(&mut w, right, Some(Working), 1, true);
    agent(&mut w, right, Some(Done), 2, true);
    assert!(w.tab_bell(tab_of(&w, right)));
    let terminal = (w.machines.local_id().clone(), w.panes[&right].terminal.clone().unwrap());
    assert!(!w.viewed_terminals().contains(&terminal), "so it notifies");
    show(&mut w, r#"{ "format": 1, "root": { "type": "panes" } }"#);
    w.note_viewed();
    assert!(!w.tab_bell(tab_of(&w, right)) && w.viewed_terminals().contains(&terminal));
}
