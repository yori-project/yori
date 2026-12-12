//! Why a machine can't be asked anything now, in the words the Share
//! dialog and a person card both say it.

use super::Reach;

/// Why a machine can't be asked now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreachable {
    /// Connected, but it stopped answering.
    NotAnswering,
    /// Not connected: offline, still being dialed, not trusting this home.
    NotReached,
}

impl Unreachable {
    /// Why `reach` can't be asked now; none while it answers.
    pub fn of(reach: &Reach) -> Option<Unreachable> {
        match reach {
            Reach::Local | Reach::Online { .. } => None,
            Reach::NotAnswering => Some(Unreachable::NotAnswering),
            _ => Some(Unreachable::NotReached),
        }
    }

    /// "studio isn't answering", "studio can't be reached now".
    pub fn words(self, machine: &str) -> String {
        match self {
            Unreachable::NotAnswering => format!("{machine} isn't answering"),
            Unreachable::NotReached => format!("{machine} can't be reached now"),
        }
    }

    /// What waits for it: "until it does" answer again, "until it can" be
    /// reached.
    pub fn until(self) -> &'static str {
        match self {
            Unreachable::NotAnswering => "until it does",
            Unreachable::NotReached => "until it can",
        }
    }
}
