//! The **person card** (product.md): what a click on a person's avatar
//! opens, one per window, over it. It says their name, role, whether
//! they're here and their key; for an Owner of the session's machine
//! looking at a member, the role choice and Remove from the session too,
//! asked of the daemon as the Share dialog asks them (D3). "+N" opens a
//! short list of the people past the avatars drawn, each name a card.
//!
//! What it holds is only where it was opened and what its buttons wait
//! on: everything it says is worked out again from what the daemon told
//! ([`shown`]), so it follows the session's listing and who has access
//! while open. `model::workspace::person_card` opens it and does what its
//! buttons do, and `ui::person_card` draws it where the avatar is drawn.

mod shown;
#[cfg(test)]
mod tests;

use super::chat::ChatKey;
use super::layout::PaneId;
use super::machines::MachineId;
use crate::language::Said;
pub use shown::{Controls, Facts, Shown, shown};
use yori_client::session_chat::MessageNumber;
use yori_client::{Fingerprint, PinId, Role, SessionId, TerminalId, Untrusting};

/// What is open of a person card in a window.
#[derive(Debug, Clone, PartialEq)]
pub enum Open {
    /// "+N"'s short list: the people past the avatars drawn there, drawn
    /// at that "+N" (`more`).
    List {
        /// The "+N" it was opened from.
        more: Place,
    },
    /// One person's card.
    Card(PersonCard),
}

/// One person's card.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonCard {
    /// Whom, as the place draws them.
    pub of: Place,
    /// The avatar or "+N" it is drawn at: `of`, or the "+N" of the list it
    /// was opened from. It closes once that isn't drawn.
    pub at: Place,
    /// What its buttons are doing.
    pub stage: Stage,
    /// The daemon's words for the last refusal, until the next ask.
    pub said: Option<Said>,
}

impl PersonCard {
    /// The card of whom `of` draws, at `at`, nothing asked.
    pub fn new(of: Place, at: Place) -> PersonCard {
        PersonCard { of, at, stage: Stage::Shown, said: None }
    }
}

/// Where an avatar is drawn and whom it stands for: the copy of the
/// avatar clicked (the same person may be drawn on several rows, entries
/// or groups at once), and the key drawn there when it was clicked, so a
/// click never opens whoever is drawn in that place a frame later, and the
/// card goes with the copy it was opened from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// A person in a pane's bar.
    PaneBar {
        /// The pane.
        pane: PaneId,
        /// Their key.
        key: Fingerprint,
    },
    /// A pane bar's "+N".
    PaneBarMore {
        /// The pane.
        pane: PaneId,
    },
    /// A person on a session's row, or one of its terminals', in the
    /// sidebar.
    Session {
        /// Its machine.
        machine: MachineId,
        /// The session.
        session: SessionId,
        /// Which of its rows.
        row: SidebarRow,
        /// Their key.
        key: Fingerprint,
    },
    /// A sidebar row's "+N".
    SessionMore {
        /// Its machine.
        machine: MachineId,
        /// The session.
        session: SessionId,
        /// Which of its rows.
        row: SidebarRow,
    },
    /// The machine's owner on a row under "Shared with you".
    SharedOwner {
        /// The machine.
        machine: MachineId,
        /// The session.
        session: SessionId,
    },
    /// The first asker on the driver's ask card in a pane.
    Asker {
        /// The pane.
        pane: PaneId,
        /// Their key.
        key: Fingerprint,
    },
    /// A sender's group in a session's chat.
    ChatSender {
        /// The chat.
        chat: ChatKey,
        /// The group's first message: its device sent it.
        first: MessageNumber,
    },
    /// A person in a chat's people view.
    ChatPerson {
        /// The chat.
        chat: ChatKey,
        /// Their key: the machine's for its owners.
        key: Fingerprint,
    },
    /// A person on an entry of a session's history tab.
    History {
        /// The tab's pane.
        pane: PaneId,
        /// The entry, by its number.
        entry: u64,
        /// Their key.
        key: Fingerprint,
    },
}

/// Which of a session's rows in the sidebar: its own, or one of its
/// terminals', each under its pin or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarRow {
    /// The terminal whose row it is; `None` for the session's own.
    pub terminal: Option<TerminalId>,
    /// The pin it is drawn under, if any.
    pub pin: Option<PinId>,
}

impl Place {
    /// It is a "+N": a click opens the list.
    pub fn is_more(&self) -> bool {
        matches!(self, Place::PaneBarMore { .. } | Place::SessionMore { .. })
    }

    /// The pane whose bar it is in, for its pane to be focused.
    pub fn pane_bar(&self) -> Option<PaneId> {
        match self {
            Place::PaneBar { pane, .. } | Place::PaneBarMore { pane } => Some(*pane),
            _ => None,
        }
    }
}

/// What a card's buttons are doing: one thing at a time, each ask under
/// its own number, so an answer acts only on the card that asked, at the
/// stage it asked from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// Nothing asked.
    Shown,
    /// A role asked for, until its machine answers.
    Changing {
        /// The role asked for.
        role: Role,
        /// The ask.
        ask: u64,
    },
    /// What removing them would end, asked of the daemon.
    Previewing {
        /// The ask.
        ask: u64,
    },
    /// "Remove kai from api? …": asked, with the daemon's preview.
    Asking(Box<Untrusting>),
    /// Their removal, exactly as previewed, until its machine answers.
    Removing {
        /// The ask.
        ask: u64,
    },
}

impl Stage {
    /// The ask it waits on, if it waits.
    pub fn ask(&self) -> Option<u64> {
        match self {
            Stage::Changing { ask, .. } | Stage::Previewing { ask } | Stage::Removing { ask } => Some(*ask),
            Stage::Shown | Stage::Asking(_) => None,
        }
    }
}

/// Something clickable in an open card or list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// Outside it: a click closes it, and does nothing else.
    Outside,
    /// The card itself.
    Card,
    /// A name in the list: that person's card.
    Row(Place),
    /// A role chosen.
    Role(Role),
    /// "Remove from api…": asks first.
    Remove,
    /// "Remove kai from api", once asked.
    ConfirmRemove,
    /// "Keep", once asked.
    Keep,
}

/// A person as the place they were clicked in draws them now (its own
/// drawing function's colour, initials and name), and what the card goes
/// by besides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    /// The session's machine.
    pub machine: MachineId,
    /// The session.
    pub session: SessionId,
    /// Their key (the machine's for its owners drawn as one).
    pub key: Fingerprint,
    /// Their name, as drawn.
    pub name: String,
    /// Their initials, as drawn.
    pub initials: String,
    /// Their colour, as drawn.
    pub colour: usize,
    /// The place draws them as you: the daemon's `is_you`, or this home's
    /// own key.
    pub you: bool,
    /// The place draws the machine's owners as one person, the machine
    /// (the chat's people, "Shared with you").
    pub owners: bool,
    /// The pane bar it was drawn in, whose looking-at report adds
    /// "· looking at it".
    pub looking_in: Option<PaneId>,
}
