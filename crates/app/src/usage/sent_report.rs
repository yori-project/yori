//! What a report says: exactly the fields the privacy policy lists.

use super::saved::Saved;
use crate::model::workspace::usage::OwnedMachine;
use serde::Serialize;

/// The most machines the collector takes in one report.
const MAX_MACHINES: usize = 256;
/// The most sessions it takes for one machine.
const MAX_SESSIONS: usize = 100_000;

/// A report, as it is sent.
#[derive(Debug, Serialize)]
pub(super) struct Report {
    /// The install's usage ID.
    install: String,
    /// One entry for each machine the person owns.
    machines: Vec<Machine>,
}

#[derive(Debug, Serialize)]
struct Machine {
    /// Its usage ID; left out where its daemon never told one.
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// How many sessions it has; left out where it wasn't reached.
    #[serde(skip_serializing_if = "Option::is_none")]
    sessions: Option<usize>,
}

impl Report {
    /// The report of `machines`, each under the usage ID it last told, as
    /// `saved` has them.
    pub fn of(saved: &Saved, machines: &[OwnedMachine]) -> Report {
        let machine = |m: &OwnedMachine| Machine {
            id: saved.machine_id(&m.key).map(str::to_string),
            sessions: m.sessions.map(|count| count.min(MAX_SESSIONS)),
        };
        Report {
            install: saved.install().to_string(),
            machines: machines.iter().take(MAX_MACHINES).map(machine).collect(),
        }
    }
}

#[cfg(test)]
mod tests;
