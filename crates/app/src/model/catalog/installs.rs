//! What's installed on each machine, and when to look again.

use super::{Installed, LOOK_AGAIN};
use crate::model::machines::MachineId;
use std::collections::HashMap;
use std::time::Instant;

/// One machine's look, as far as it has got.
#[derive(Debug, Clone, PartialEq)]
enum Look {
    /// Being looked at; what was found before, if anything.
    Looking(Option<(Installed, Instant)>),
    /// Found, at that time.
    Found(Installed, Instant),
    /// The last look failed: looked at again when next asked.
    Failed,
}

/// What's installed on each machine, and when to look again. The
/// model never runs anything: it says which machines to look at
/// ([`Installs::take_asks`]) and hears back through [`Installs::on_found`].
#[derive(Debug, Clone, Default)]
pub struct Installs {
    machines: HashMap<MachineId, Look>,
    asks: Vec<MachineId>,
}

impl Installs {
    /// What `machine` was last found to have, if it has been looked at.
    pub fn of(&self, machine: &MachineId) -> Option<&Installed> {
        match self.machines.get(machine)? {
            Look::Found(i, _) | Look::Looking(Some((i, _))) => Some(i),
            _ => None,
        }
    }

    /// Whether `machine` is being looked at and nothing is known of it yet.
    pub fn looking(&self, machine: &MachineId) -> bool {
        matches!(self.machines.get(machine), Some(Look::Looking(None)))
    }

    /// Whether the last look at `machine` failed, with nothing known of it.
    pub fn failed(&self, machine: &MachineId) -> bool {
        matches!(self.machines.get(machine), Some(Look::Failed))
    }

    /// How many looks have been asked for and aren't back yet.
    pub fn pending(&self) -> usize {
        self.machines.values().filter(|l| matches!(l, Look::Looking(_))).count()
    }

    /// `machine` was reached (an Owner of it: the daemon refuses anyone
    /// else's exec): look at it unless that's done or under way.
    pub fn reached(&mut self, machine: &MachineId) {
        match self.machines.get(machine) {
            Some(Look::Looking(_)) | Some(Look::Found(..)) => {}
            Some(Look::Failed) | None => {
                self.machines.insert(machine.clone(), Look::Looking(None));
                self.asks.push(machine.clone());
            }
        }
    }

    /// The window gained focus at `now`: each machine looked at
    /// [`LOOK_AGAIN`] or more ago is looked at again, keeping what it had
    /// meanwhile, and one whose look failed too.
    pub fn on_focus(&mut self, now: Instant) {
        for (id, look) in self.machines.iter_mut() {
            match look {
                Look::Found(i, at) if now.duration_since(*at) >= LOOK_AGAIN => {
                    *look = Look::Looking(Some((std::mem::take(i), *at)));
                    self.asks.push(id.clone());
                }
                Look::Failed => {
                    *look = Look::Looking(None);
                    self.asks.push(id.clone());
                }
                _ => {}
            }
        }
    }

    /// A look at `machine` came back at `now`. Whether what's known changed.
    pub fn on_found(&mut self, machine: &MachineId, result: Result<Installed, String>, now: Instant) -> bool {
        let Some(look) = self.machines.get_mut(machine) else { return false };
        let before = match look {
            Look::Looking(Some((i, _))) | Look::Found(i, _) => Some(i.clone()),
            _ => None,
        };
        *look = match result {
            Ok(found) => Look::Found(found, now),
            // Keep what an earlier look found; a failed first look is tried
            // again at the next focus or reach.
            Err(_) => match before.clone() {
                Some(i) => Look::Found(i, now),
                None => Look::Failed,
            },
        };
        self.of(machine) != before.as_ref()
    }

    /// `machine` is forgotten (no longer listed).
    pub fn forget(&mut self, machine: &MachineId) {
        self.machines.remove(machine);
    }

    /// The machines to look at now.
    pub fn take_asks(&mut self) -> Vec<MachineId> {
        std::mem::take(&mut self.asks)
    }
}
