//! How the terminals working in a checkout are named, to the person about
//! to change it under them: the branch
//! switcher's question and Clean up's dialog say it the same way.

use super::Workspace;
use crate::language::messages::{changes, words};
use crate::language::{Said, Theirs};
use crate::model::machines::MachineId;
use crate::model::machines::SessionView;
use yori_client::Terminal;

/// A terminal working in a checkout.
pub(super) struct Worker {
    /// A catalog agent runs in it.
    pub agent: bool,
    /// Where it is: its session and its machine.
    pub place: Said,
}

impl Worker {
    /// "A terminal in web · studio works here.", or "… and 2 more work
    /// here."; nothing for no workers.
    pub(super) fn all_here(workers: &[Worker]) -> Option<Said> {
        let (first, others) = workers.split_first()?;
        let place = first.place.clone();
        let more = others.len() as u64;
        Some(match (first.agent, more) {
            (true, 0) => changes::agent_here(place).into(),
            (true, _) => changes::agent_and_more_here(place, more).into(),
            (false, 0) => changes::terminal_here(place).into(),
            (false, _) => changes::terminal_and_more_here(place, more).into(),
        })
    }
}

impl Workspace {
    /// The terminal `t` of `s` on `machine`, working in a checkout.
    pub(super) fn worker_in(&self, machine: &MachineId, s: &SessionView, t: &Terminal) -> Worker {
        let name = self.machines.get(machine).map(|m| m.name.as_str()).unwrap_or_default();
        Worker {
            agent: self.agent_of(machine, t).is_some(),
            place: words::joined(Theirs::name(&s.name), Theirs::name(name)).into(),
        }
    }
}
