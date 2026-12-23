//! The agents panel at the sidebar's foot: its rows, and how it shares the sidebar's height with the machines' rows.

use super::{AGENTS_LABEL, GROUP_GAP, GROUP_LABEL, Placed, ROW, ROW_GAP, Row, SECTION_GAP, Section, rows, view_height};
use crate::model::sidebar_top::rows_top;
use crate::model::workspace::Workspace;
use yori_client::agents::State;

/// The agents section's rows (a panel of its own at the
/// sidebar's foot, scrolled apart from the machines): its label, then a
/// row per agent; and their height. Empty with no agent.
pub fn agent_rows(w: &Workspace) -> (Vec<Placed>, f32) {
    let agents = agents(w);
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

/// How the sidebar's height between its rows' top and its footer is shared: the
/// agents panel at the foot is as tall as its rows until it would meet the
/// machines' rows; from then it keeps that room, never less than
/// [`AGENTS_SHARE`] of the height (or its rows'), and scrolls on its own. The
/// machines' rows take the rest, from the top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
    /// The machines' rows' view: its height, from [`rows_top`].
    pub machines: f32,
    /// Where the agents panel starts (its label), from the window's top.
    pub agents_top: f32,
    /// The agents panel's height, its label included (0: none).
    pub agents: f32,
}

/// The least share of the height the agents panel keeps once the
/// machines' rows fill the rest.
pub const AGENTS_SHARE: f32 = 0.4;

/// [`Split`] for `w` in a window `height` high.
pub fn split(w: &Workspace, height: f32) -> Split {
    let top = rows_top(w);
    // The note above the footer, while it shows, takes its room first.
    let width = w.sidebar_shown().width().unwrap_or(w.win().sidebar_width);
    let note = crate::model::sidebar_note::room(w, width);
    let view = (view_height(top, height) - note).max(0.0);
    let (_, agents_total) = agent_rows(w);
    if agents_total == 0.0 {
        return Split { machines: view, agents_top: top + view, agents: 0.0 };
    }
    let (_, machines_total) = rows(w);
    let room = (view - machines_total - SECTION_GAP).max(0.0);
    let floor = agents_total.min(view * AGENTS_SHARE);
    let agents = agents_total.min(room.max(floor)).min(view);
    let machines = (view - agents - SECTION_GAP).max(0.0);
    Split { machines, agents_top: top + view - agents, agents }
}

/// The agents section's rows: every agent, on every machine and in
/// sessions shared with you ([`super::agent_list::listed`](crate::model::agent_list::listed): catalog agents
/// and programs that report); by machine (the sidebar's
/// order), then as each machine lists them (when started).
pub fn agents(w: &Workspace) -> Vec<crate::model::agent_list::Listed> {
    crate::model::agent_list::in_window(w)
}
