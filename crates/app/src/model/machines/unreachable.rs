//! Why a machine can't be asked anything now, in the words the Share
//! dialog and a person card both say it.

use super::Reach;
use crate::language::messages::refusals;
use crate::language::{Message, Theirs};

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
    pub fn words(self, machine: &str) -> Message {
        let machine = Theirs::name(machine);
        match self {
            Unreachable::NotAnswering => refusals::not_answering(machine),
            Unreachable::NotReached => refusals::cant_be_reached(machine),
        }
    }
}
