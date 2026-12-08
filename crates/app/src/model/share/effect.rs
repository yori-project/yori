//! What the Share dialog asks of a machine's client.

use crate::model::machines::MachineId;
use std::time::Duration;
use yori_client::{Fingerprint, InviteId, JoinId, Role, SessionId, Untrusting};

/// What the dialog asks of a machine's client (`bridge`).
#[derive(Debug, Clone, PartialEq)]
pub enum ShareEffect {
    /// Make an invite and wait on it while the app runs: its
    /// answer and everything after come back by `ask`.
    Invite {
        /// Names the invitation from now on.
        ask: u64,
        /// The session's machine.
        machine: MachineId,
        /// The session.
        session: SessionId,
        /// What it grants.
        role: Role,
        /// How long it works.
        expires: Duration,
        /// Where they join from.
        from: yori_client::JoinFrom,
    },
    /// Answer a join: `yes` lets them in.
    Confirm {
        /// The invitation.
        ask: u64,
        /// Which join.
        join: JoinId,
        /// Let in, or refuse.
        yes: bool,
    },
    /// Stop waiting on an invitation (it was taken away).
    StopWaiting {
        /// The invitation.
        ask: u64,
    },
    /// Take an unused invite away (the dialog's Revoke).
    Revoke {
        /// Its machine.
        machine: MachineId,
        /// Which.
        invite: InviteId,
    },
    /// Read `machine`'s home relay, as its client was told it: the relay a code
    /// for anywhere waits at.
    ReadRelay {
        /// The machine.
        machine: MachineId,
    },
    /// Read who has access: `Trust` and `Invites`.
    Read {
        /// The machine.
        machine: MachineId,
    },
    /// Hear when who has access to `machine` changes, from now on, in
    /// place of any machine heard before: one at a time,
    /// the open dialog's.
    Hear {
        /// The machine.
        machine: MachineId,
    },
    /// Change a member's role in a session.
    SetRole {
        /// The machine.
        machine: MachineId,
        /// Whom: their fingerprint.
        who: Fingerprint,
        /// The session.
        session: SessionId,
        /// Their role from now on.
        role: Role,
    },
    /// What removing a member from a session would end.
    Preview {
        /// The machine.
        machine: MachineId,
        /// Whom: their fingerprint.
        who: Fingerprint,
        /// The session.
        session: SessionId,
    },
    /// Remove them, exactly as previewed.
    Remove {
        /// The machine.
        machine: MachineId,
        /// What the preview said.
        preview: Untrusting,
    },
}
