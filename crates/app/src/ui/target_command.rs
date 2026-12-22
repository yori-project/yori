//! What a click on a button that only runs a command runs.

use super::scene::Target;
use crate::model::commands::Command;

/// The command `target` runs: Add machine connects one, the sidebar's
/// toggle collapses or opens it, and the rail's Agents and the agents
/// section's heading open the Agents view.
pub(super) fn of(target: &Target) -> Command {
    match target {
        Target::Extensions => Command::Extensions,
        Target::AddMachine => Command::ConnectMachine,
        Target::ToggleSidebar => Command::ToggleSidebar,
        _ => Command::AgentsView,
    }
}
