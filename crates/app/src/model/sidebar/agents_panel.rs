//! The agents panel's rows.

use super::{AGENTS_LABEL, GROUP_GAP, GROUP_LABEL, Placed, ROW, ROW_GAP, Row, Section};
use crate::model::agent_list::Listed;
use crate::model::workspace::Workspace;
use yori_client::agents::State;

/// The agents section's rows (a panel of its own at the
/// sidebar's foot, scrolled apart from the machines): its label, then a
/// row per agent; and their height. Empty with no agent.
pub fn agent_rows(w: &Workspace) -> (Vec<Placed>, f32) {
    rows_of_agents(&agents(w))
}

/// [`agent_rows`], for `agents`.
pub(super) fn rows_of_agents(agents: &[Listed]) -> (Vec<Placed>, f32) {
    if agents.is_empty() {
        return (Vec::new(), 0.0);
    }
    let mut out =
        vec![Placed { row: Row::Section(Section::Agents), y: 0.0, h: AGENTS_LABEL, tree: false, indent: 0.0 }];
    let mut y = AGENTS_LABEL;
    // By state, most urgent first, only those with any.
    let groups = State::ALL.into_iter().filter(|group| agents.iter().any(|a| a.state == *group));
    for (i, group) in groups.enumerate() {
        if i > 0 {
            y += GROUP_GAP;
        }
        let rows = agents.iter().filter(|a| a.state == group);
        out.push(Placed { row: Row::AgentGroup(group), y, h: GROUP_LABEL, tree: false, indent: 0.0 });
        y += GROUP_LABEL;
        for a in rows {
            out.push(Placed { row: Row::Agent(Box::new(a.clone())), y, h: ROW, tree: false, indent: 0.0 });
            y += ROW + ROW_GAP;
        }
    }
    (out, y)
}

/// The agents section's rows: every agent, on every machine and in
/// sessions shared with you ([`super::agent_list::listed`](crate::model::agent_list::listed): catalog agents
/// and programs that report); by machine (the sidebar's
/// order), then as each machine lists them (when started).
pub fn agents(w: &Workspace) -> Vec<Listed> {
    crate::model::agent_list::in_window(w)
}
