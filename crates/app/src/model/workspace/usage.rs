//! What a usage report holds of the machines a person owns, gathered when
//! one is due: each machine reached now is asked its usage ID, and those
//! still being dialed are waited for, a minute at most. Its own module as
//! the one place that decides which machines a report counts.

use super::{Daemon, Effect, Workspace};
use crate::model::machines::{Kind, MachineId, MachineView, Reach};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use yori_client::{Connection, UsageId};

/// The longest a report waits for machines to answer.
pub const GATHER_WITHIN: Duration = Duration::from_secs(60);
/// What this machine is known by in the app's own usage file: its id is its
/// key only once its daemon has said it.
const THIS_MACHINE: &str = "local";

/// One machine the person owns, as a report counts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedMachine {
    /// The app's id for it, which never leaves this device.
    pub key: String,
    /// The usage ID its daemon told just now, if it did.
    pub told: Option<UsageId>,
    /// How many sessions it lists; `None` when it isn't reached.
    pub sessions: Option<usize>,
}

/// Every machine the person owns, gathered for a report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gathered {
    /// The round it was gathered for.
    pub round: u64,
    /// The machines, in the sidebar's order.
    pub machines: Vec<OwnedMachine>,
    /// Whether these are all there are: this machine's daemon has listed
    /// the machines it dials.
    pub complete: bool,
}

/// A gathering under way.
#[derive(Debug, Clone)]
pub struct Gathering {
    round: u64,
    until: Instant,
    /// The machines asked for their usage ID, with the answer once it comes.
    asked: BTreeMap<MachineId, Option<Answer>>,
}

/// A machine's answer: its usage ID, or none where it has none to tell.
type Answer = Option<UsageId>;

/// Whether a machine can say what a report counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// Connected, its sessions listed.
    Reached,
    /// Perhaps soon.
    Pending,
    /// Not now.
    NotReached,
}

impl Gathering {
    /// Gather the machines for report round `round`, from now.
    pub fn new(round: u64, now: Instant) -> Gathering {
        Gathering { round, until: now + GATHER_WITHIN, asked: BTreeMap::new() }
    }

    /// When it stops waiting.
    pub fn until(&self) -> Instant {
        self.until
    }

    /// Machine `machine` answered for its usage ID.
    pub fn answered(&mut self, machine: &MachineId, answer: Answer) {
        if let Some(asked) = self.asked.get_mut(machine) {
            *asked = Some(answer);
        }
    }

    /// Ask the machines of `w` reached since for their usage IDs: every
    /// machine it owns, once each has answered or the time is up.
    pub fn turn(&mut self, w: &mut Workspace, now: Instant) -> Option<Gathered> {
        let reached = w.machines.visible_owned().filter(|m| w.standing(m) == Standing::Reached);
        let unasked: Vec<MachineId> = reached.map(|m| m.id.clone()).filter(|id| !self.asked.contains_key(id)).collect();
        for machine in unasked {
            self.asked.insert(machine.clone(), None);
            w.effects.push(Effect::UsageId { machine });
        }
        if now < self.until && self.awaits(w) {
            return None;
        }
        let machines = w.machines.visible_owned().map(|m| self.counted(w, m)).collect();
        Some(Gathered { round: self.round, machines, complete: w.machines.listed })
    }

    /// Whether an answer may still come.
    fn awaits(&self, w: &Workspace) -> bool {
        let list_awaited = !w.machines.listed && !matches!(w.daemon, Daemon::Unavailable(_));
        list_awaited
            || w.machines.visible_owned().any(|m| match w.standing(m) {
                Standing::Reached => matches!(self.asked.get(&m.id), Some(None)),
                Standing::Pending => true,
                Standing::NotReached => false,
            })
    }

    fn counted(&self, w: &Workspace, machine: &MachineView) -> OwnedMachine {
        let key = if machine.kind == Kind::Local { THIS_MACHINE } else { machine.id.as_str() };
        OwnedMachine {
            key: key.to_string(),
            told: self.asked.get(&machine.id).copied().flatten().flatten(),
            sessions: (w.standing(machine) == Standing::Reached).then_some(machine.sessions.len()),
        }
    }
}

impl Workspace {
    /// Whether `machine` can say what a report counts, as it is now.
    fn standing(&self, machine: &MachineView) -> Standing {
        let connected = match (&self.daemon, &machine.reach) {
            (Daemon::Unavailable(_), _) => return Standing::NotReached,
            (Daemon::Connecting, _) | (_, Reach::Connecting) => false,
            (Daemon::Connected, Reach::Local) => self.local_connection != Some(Connection::Lost),
            (Daemon::Connected, Reach::Online { .. }) => true,
            (_, Reach::NotAnswering | Reach::Offline { .. } | Reach::NotTrusted { .. } | Reach::NotChecked) => {
                return Standing::NotReached;
            }
        };
        if connected && machine.listed { Standing::Reached } else { Standing::Pending }
    }
}

#[cfg(test)]
mod tests;
