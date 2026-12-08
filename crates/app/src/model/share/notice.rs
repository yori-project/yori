//! What comes back to the Share dialog from a machine's client.

use super::Access;
use crate::model::machines::MachineId;
use yori_client::{Fingerprint, Invite, InviteEvent, InviteId, Untrusting};

/// What changed, as the dialog was told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    /// A member's role.
    Role {
        /// Whom.
        who: Fingerprint,
    },
    /// An invite taken away.
    Revoked {
        /// Which.
        invite: InviteId,
    },
    /// A member removed from the session.
    Removed {
        /// Whom, by name.
        name: String,
        /// Their key.
        who: Fingerprint,
    },
}

/// What came back for the dialog (`bridge`).
#[derive(Debug)]
pub enum ShareNotice {
    /// The invite was made (its key code, shown once), or why not.
    Invited {
        /// The ask.
        ask: u64,
        /// The machine it was asked of.
        machine: MachineId,
        /// It, and its key code.
        result: Result<(Invite, String), String>,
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
    /// Whether `machine` says when who has access changes.
    Hears {
        /// The machine.
        machine: MachineId,
        /// It does.
        hears: bool,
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
        /// What it said.
        result: Result<Access, String>,
    },
    /// A change was made, or refused.
    Changed {
        /// The machine.
        machine: MachineId,
        /// What.
        what: Changed,
        /// Done, or why not.
        result: Result<(), String>,
    },
    /// What removing someone would end, or why it can't be said.
    Previewed {
        /// The machine.
        machine: MachineId,
        /// Whom.
        who: Fingerprint,
        /// What.
        result: Result<Untrusting, String>,
    },
}
