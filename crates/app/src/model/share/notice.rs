//! What comes back to the Share dialog from a machine's client.

use super::{Access, Asker};
use crate::language::Said;
use crate::model::layout::WindowId;
use crate::model::machines::MachineId;
use yori_client::{Fingerprint, Invite, InviteEvent, Untrusting};

/// What changed, as the dialog was told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    /// A member's role.
    Role {
        /// Whom.
        who: Fingerprint,
    },
    /// A member removed from the session.
    Removed {
        /// Whom, by name.
        name: String,
        /// Their key.
        who: Fingerprint,
        /// The sessions they lost, by name, as the preview said.
        sessions: Vec<String>,
    },
}

/// What came back for the dialog (`bridge`).
#[derive(Debug)]
pub enum ShareNotice {
    /// The invite was made (its key code, shown once), or why not.
    Invited {
        /// The ask.
        ask: u64,
        /// The window whose dialog asked.
        by: WindowId,
        /// The machine it was asked of.
        machine: MachineId,
        /// It, and its key code.
        result: Result<(Invite, String), Said>,
    },
    /// Something happened to an invitation the app waits on.
    Invitation {
        /// The ask.
        ask: u64,
        /// What.
        event: InviteEvent,
    },
    /// `machine`'s home relay: its `y1:` address there, as its daemon told
    /// its client, or `None` where it told none.
    Relay {
        /// The machine.
        machine: MachineId,
        /// Its `y1:` address, or why it has none; `None` while not told.
        address: Option<Result<String, yori_client::NoRelay>>,
    },
    /// Who has access to `machine` changed, as it said.
    AccessChanged {
        /// The machine.
        machine: MachineId,
    },
    /// Who has access, or why it couldn't be read.
    Read {
        /// The machine.
        machine: MachineId,
        /// The read's number.
        read: u64,
        /// What it said.
        result: Result<Access, Said>,
    },
    /// An invite was taken away, or why not, as the dialog of `by` asked.
    Revoked {
        /// The machine.
        machine: MachineId,
        /// The window whose dialog asked.
        by: WindowId,
        /// Whether it was.
        result: Result<(), Said>,
    },
    /// A change was made, or refused.
    Changed {
        /// The machine.
        machine: MachineId,
        /// What.
        what: Changed,
        /// What asked.
        by: Asker,
        /// Done, or why not.
        result: Result<(), Said>,
    },
    /// What removing someone would end, or why it can't be said.
    Previewed {
        /// The machine.
        machine: MachineId,
        /// Whom.
        who: Fingerprint,
        /// What asked.
        by: Asker,
        /// What.
        result: Result<Untrusting, Said>,
    },
}
