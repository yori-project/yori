//! An invitation the Share dialog made, as the app keeps it while it waits.

use crate::language::Said;
use crate::model::layout::WindowId;
use crate::model::machines::MachineId;
use yori_client::{Invite, JoinId, SessionId};

/// An invite this app made and waits on while it runs: its key code
/// is kept in memory only, never written anywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitation {
    /// The window whose dialog made it: told when taking it away is
    /// refused.
    pub window: WindowId,
    /// The machine it is on.
    pub machine: MachineId,
    /// Its session.
    pub session: SessionId,
    /// The invite as its machine listed it.
    pub invite: Invite,
    /// Its key code.
    pub code: String,
    /// The line the joiner runs.
    pub line: String,
    /// Someone has joined with it.
    pub joined: bool,
    /// Who asked to join with it, by join: the names they offered.
    pub asked: Vec<(JoinId, String)>,
    /// What its machine last noticed of joins with it that nobody was asked
    /// about. Apart from what the dialog says happened last, so it never
    /// hides how a join ended.
    pub notice: Option<Said>,
}
