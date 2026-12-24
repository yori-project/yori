//! What a report says: exactly the fields the privacy policy lists.

use super::saved::Saved;
use crate::model::workspace::usage::{OwnedMachine, ReachedMachine};
use serde::Serialize;
use yori_client::System;
use yori_version::Version;

/// The most machines the collector takes in one report.
const MAX_MACHINES: usize = 256;
/// The most sessions it takes for one machine.
const MAX_SESSIONS: usize = 100_000;
/// How many numbers it takes in a version, and the most digits in each.
const VERSION_NUMBERS: usize = 3;
const MAX_VERSION_DIGITS: usize = 5;

/// A report, as it is sent.
#[derive(Debug, Serialize)]
pub(super) struct Report {
    /// The install's usage ID.
    install: String,
    /// The app's own system and release.
    #[serde(flatten)]
    runs: Runs,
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
    /// Its daemon's system and release; neither where it wasn't reached.
    #[serde(flatten)]
    runs: Runs,
}

/// Which system and which release of Yori the app or a machine runs, each
/// left out where it isn't known.
#[derive(Debug, Default, Serialize)]
struct Runs {
    /// One of the three systems' words.
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<&'static str>,
    /// A published release's number: never a build of someone's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
}

impl Report {
    /// The report of `machines`, each under the usage ID it last told, as
    /// `saved` has them, from an app of version `app`.
    pub fn of(saved: &Saved, app: Version, machines: &[OwnedMachine]) -> Report {
        let machine = |m: &OwnedMachine| Machine {
            id: saved.machine_id(&m.key).map(str::to_string),
            sessions: m.reached.as_ref().map(|reached| reached.sessions.min(MAX_SESSIONS)),
            runs: m.reached.as_ref().map(Runs::of_machine).unwrap_or_default(),
        };
        Report {
            install: saved.install().to_string(),
            runs: Runs::of_app(app),
            machines: machines.iter().take(MAX_MACHINES).map(machine).collect(),
        }
    }
}

impl Runs {
    fn of_app(app: Version) -> Runs {
        let release = app.released.then_some(app.release);
        Runs { system: System::of_this_build().map(System::word), version: release.and_then(taken_version) }
    }

    fn of_machine(machine: &ReachedMachine) -> Runs {
        let version = machine.release.as_deref().and_then(taken_version);
        Runs { system: machine.system.map(System::word), version }
    }
}

/// `release` if the collector takes it as a version. It refuses a whole
/// report for one it doesn't, and a daemon can say anything.
fn taken_version(release: &str) -> Option<String> {
    let is_number = |n: &str| (1..=MAX_VERSION_DIGITS).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
    let is_taken = release.split('.').count() == VERSION_NUMBERS && release.split('.').all(is_number);
    is_taken.then(|| release.to_string())
}

#[cfg(test)]
mod tests;
