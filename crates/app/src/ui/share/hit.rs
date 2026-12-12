//! Something clickable in the Share dialog: what each button, choice and
//! person's control is when clicked. Its own module as the names the
//! automation socket and the app's clicks share.

use crate::model::share::{Copied, Works};
use yori_client::{Fingerprint, InviteId, JoinFrom, Role};

/// Something clickable in the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// Outside the card: a click closes it.
    Outside,
    /// The card itself.
    Card,
    /// The close button.
    Close,
    /// A "They can" choice.
    TheyCan(Role),
    /// An "Invite works for" choice.
    Works(Works),
    /// A "They join from" choice.
    From(JoinFrom),
    /// "Make key code".
    Make,
    /// "Copy": the line the joiner runs; "Copy address": a code for
    /// anywhere's `y1:` address.
    Copy(Copied),
    /// "Let in", for the join asked about.
    LetIn,
    /// "Refuse".
    Refuse,
    /// A member's role choice.
    MemberRole(Fingerprint, Role),
    /// A member's "Remove": asks first.
    Remove(Fingerprint),
    /// "Remove …" once asked.
    ConfirmRemove,
    /// "Keep" once asked.
    Keep,
    /// An unused invite's "Revoke".
    Revoke(InviteId),
    /// The footer's "session's history": opens the session's history tab.
    History,
}

impl From<Hit> for crate::ui::scene::Target {
    fn from(hit: Hit) -> Self {
        crate::ui::scene::Target::Share(hit)
    }
}
