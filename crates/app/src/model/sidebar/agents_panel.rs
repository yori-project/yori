//! The agents panel's rows.

use super::{AGENTS_LABEL, GROUP_GAP, GROUP_LABEL, Placed, ROW, ROW_GAP, Row, Section};
use crate::model::agent_list::Listed;
use crate::model::blocks::{LayoutPiece, pieces};
use crate::model::workspace::Workspace;
use yori_client::agents::State;

/// The agents section's rows (a panel of its own at the
/// sidebar's foot, scrolled apart from the machines): its label, then a
/// row per agent; and their height. Empty with no agent.
pub fn agent_rows(w: &Workspace) -> (Vec<Placed>, f32) {
    rows_of_agents(&agents(w), pieces::AGENTS)
}

/// [`agent_rows`], for `agents`.
pub(super) fn rows_of_agents(agents: &[Listed], pieces: &[LayoutPiece]) -> (Vec<Placed>, f32) {
    let mut out = Vec::new();
    let mut y = 0.;
    let mut have_group = false;
    for &piece in pieces {
        if piece == LayoutPiece::Heading {
            out.push(Placed { row: Row::Section(Section::Agents), y, h: AGENTS_LABEL, tree: false, indent: 0. });
            y += AGENTS_LABEL;
            continue;
        }
        let Some(group) = state(piece) else { continue };
        if !agents.iter().any(|a| a.state == group) {
            continue;
        }
        if have_group {
            y += GROUP_GAP;
        }
        have_group = true;
        let rows = agents.iter().filter(|a| a.state == group);
        out.push(Placed { row: Row::AgentGroup(group), y, h: GROUP_LABEL, tree: false, indent: 0.0 });
        y += GROUP_LABEL;
        for a in rows {
            out.push(Placed { row: Row::Agent(Box::new(a.clone())), y, h: ROW, tree: false, indent: 0.0 });
            y += ROW + ROW_GAP;
        }
    }
    if have_group || pieces == [LayoutPiece::Heading] { (out, y) } else { (Vec::new(), 0.) }
}

/// A folded custom list counts only agents its expanded sections show.
pub(crate) fn rail_agents(w: &Workspace, draws: &crate::model::blocks::Draws) -> Vec<Listed> {
    let Some(order) = draws.pieces.as_deref() else { return agents(w) };
    let mut listed = if draws.every_agent { crate::model::agent_list::unhidden(w) } else { agents(w) };
    listed.retain(|agent| order.iter().any(|&piece| state(piece) == Some(agent.state)));
    listed
}

fn state(piece: LayoutPiece) -> Option<State> {
    Some(match piece {
        LayoutPiece::NeedsYou => State::NeedsYou,
        LayoutPiece::Finished => State::Finished,
        LayoutPiece::Working => State::Working,
        LayoutPiece::Idle => State::Idle,
        LayoutPiece::Exited => State::Exited,
        _ => return None,
    })
}

/// The agents section's rows: every agent, on every machine and in
/// sessions shared with you ([`super::agent_list::listed`](crate::model::agent_list::listed): catalog agents
/// and programs that report); by machine (the sidebar's
/// order), then as each machine lists them (when started).
pub fn agents(w: &Workspace) -> Vec<Listed> {
    crate::model::agent_list::in_window(w)
}
