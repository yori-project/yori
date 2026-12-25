//! Sidebar terminal JSON serialization for the automation `state` snapshot.

use super::super::machines::MachineId;
use super::super::workspace::Workspace;
use serde_json::{Value, json};
use yori_client::agents::State;
use yori_client::{Terminal, TerminalState};

/// Serialize one sidebar terminal entry for `sidebar.sessions[].terminals[]`.
pub(super) fn sidebar_terminal(w: &Workspace, machine: &MachineId, t: &Terminal) -> Value {
    json!({
        "id": t.id.as_str(),
        "name": t.name,
        "command": t.command,
        "folder": t.folder.as_ref().map(|f| f.display().to_string()),
        "mark": w.program_of(machine, t).map(|e| e.id.as_str()),
        "state": super::terminal_state(&t.state),
        // A helper with no pane is in no agents section: its state is here.
        "agent": State::of_terminal(t).filter(|_| t.agent.is_some()).map(State::value),
        "exit_code": match &t.state { TerminalState::Exited { code, .. } => code.map(Value::from), _ => None },
    })
}
