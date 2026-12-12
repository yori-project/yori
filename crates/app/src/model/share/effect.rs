//! What the Share dialog and person cards ask of a machine's client.

use crate::model::layout::WindowId;
use crate::model::machines::MachineId;
use std::time::Duration;
use yori_client::{Fingerprint, InviteId, JoinId, Role, SessionId, Untrusting};

/// What asked for a change, so its answer reaches it: a window's Share
/// dialog or person card, by the number of its ask (one closed meanwhile,
/// and opened again on someone or somewhere else, didn't ask it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asker {
    /// The Share dialog of `window`, holding `ask` on a member's row.
    Dialog {
        /// Its window.
        window: WindowId,
        /// Its ask.
        ask: u64,
    },
    /// The person card of `window`, holding `ask`.
    Card {
        /// Its window.
        window: WindowId,
        /// Its ask.
        ask: u64,
    },
}

/// What the dialog and the cards ask of a machine's client (`bridge`).
#[derive(Debug, Clone, PartialEq)]
pub enum ShareEffect {
    /// Make an invite and wait on it while the app runs: its
    /// answer and everything after come back by `ask`.
    Invite {
        /// Names the invitation from now on.
        ask: u64,
        /// The window whose dialog asked, said back with the answer.
        by: WindowId,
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
        /// The window whose dialog took it away, or changed a choice so it
        /// went: told of a refusal.
        by: WindowId,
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
        /// The read's number, said back with its answer.
        read: u64,
    },
    /// Hear when who has access to `machine` changes, from now on (again,
    /// through its client now, if it was heard before), beside every other
    /// machine heard.
    Hear {
        /// The machine.
        machine: MachineId,
    },
    /// Stop hearing `machine`: nothing wants who has access there now.
    StopHearing {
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
        /// What asked.
        by: Asker,
    },
    /// What removing a member from a session would end.
    Preview {
        /// The machine.
        machine: MachineId,
        /// Whom: their fingerprint.
        who: Fingerprint,
        /// The session.
        session: SessionId,
        /// What asked.
        by: Asker,
    },
    /// Remove them, exactly as previewed.
    Remove {
        /// The machine.
        machine: MachineId,
        /// What the preview said.
        preview: Untrusting,
        /// What asked.
        by: Asker,
    },
}
