//! How the terminals working in a checkout are named, to the person about
//! to change it under them: the branch
//! switcher's question and Clean up's dialog say it the same way.

use super::Workspace;
use crate::model::machines::MachineId;
use crate::model::machines::SessionView;
use yori_client::Terminal;

impl Workspace {
    /// How a terminal working in a checkout is named: "a terminal in
    /// web · studio", or "an agent in …" for a catalog agent.
    pub(super) fn worker_in(&self, machine: &MachineId, s: &SessionView, t: &Terminal) -> String {
        let what = if self.agent_of(machine, t).is_some() { "an agent" } else { "a terminal" };
        let name = self.machines.get(machine).map(|m| m.name.as_str()).unwrap_or_default();
        format!("{what} in {} · {name}", s.name)
    }

    /// "a terminal in web · studio works here.", or "… (and 2 more) work
    /// here."; nothing for no workers.
    pub(super) fn work_here(workers: &[String]) -> Option<String> {
        let first = workers.first()?;
        let more = match workers.len() {
            1 => String::new(),
            n => format!(" (and {} more)", n - 1),
        };
        let verb = if workers.len() == 1 { "works" } else { "work" };
        Some(format!("{first}{more} {verb} here."))
    }
}
