//! What one sidebar row is.

use crate::language::Said;
use crate::language::messages::{panes, sidebar};
use crate::model::machines::{KeptUnseen, MachineId};
use std::path::PathBuf;
use yori_client::agents::State;
use yori_client::{GroupId, PinId, SessionId, TerminalId};

/// A section of the sidebar with a label over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// What others share with this home.
    Shared,
    /// The agents, wherever they run.
    Agents,
}

impl Section {
    /// Its label.
    pub fn label(self) -> Said {
        match self {
            Section::Shared => sidebar::shared_with_you(),
            Section::Agents => panes::agents(),
        }
        .into()
    }
}

/// What one row is.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    /// A section's label: "SHARED WITH YOU", "AGENTS".
    Section(Section),
    /// A machine.
    Machine(MachineId),
    /// "Sessions", under a machine, on its tree guide.
    SessionsLabel(MachineId),
    /// A session of a machine, under it, or under the pin whose folder it
    /// is in.
    Session {
        /// Its machine.
        machine: MachineId,
        /// The session.
        session: SessionId,
        /// The pin it's under, if it is.
        pin: Option<PinId>,
    },
    /// One terminal of a session of several, under the session.
    Terminal {
        /// Its machine.
        machine: MachineId,
        /// Its session.
        session: SessionId,
        /// The terminal.
        terminal: TerminalId,
        /// The pin its session is under, if it is.
        pin: Option<PinId>,
    },
    /// "N more" after a machine's first [`MAX_SESSION_ROWS`](crate::model::machines::MAX_SESSION_ROWS) sessions
    /// (all of them are in Jump anywhere).
    More {
        /// The machine.
        machine: MachineId,
        /// How many aren't drawn.
        hidden: usize,
    },
    /// What a machine keeps unseen (a later release's tabs and pinned
    /// items), right under its row.
    KeptUnseen {
        /// The machine.
        machine: MachineId,
        /// How many of each.
        kept: KeptUnseen,
    },
    /// A session shared with you, under "Shared with you".
    Shared {
        /// Its machine.
        machine: MachineId,
        /// The session.
        session: SessionId,
    },
    /// An agent, under "Your Agents".
    Agent(Box<crate::model::agent_list::Listed>),
    /// "Needs you", "Finished", "Working", "Idle" or "Exited" in the
    /// agents section.
    AgentGroup(State),
    /// A pin: its folder, and its group if it's in one (drawn under it).
    Pin {
        /// Its machine.
        machine: MachineId,
        /// The pin.
        pin: PinId,
        /// Its folder there.
        folder: PathBuf,
        /// Its group, if it's in one.
        group: Option<GroupId>,
        /// Its files are shown under it.
        open: bool,
    },
    /// A group of pins: its name; its pins under it unless collapsed.
    Group {
        /// Its machine.
        machine: MachineId,
        /// The group.
        group: GroupId,
        /// Its name.
        name: String,
        /// Its pins aren't drawn.
        collapsed: bool,
    },
    /// A folder's entry in a tree, `depth` levels under its top.
    Entry {
        /// Its machine.
        machine: MachineId,
        /// The open pin whose tree it is in, or none for the machine's
        /// folder tree.
        pin: Option<PinId>,
        /// Its path as its tree draws it: from home, or absolute in a
        /// pin's.
        path: String,
        /// Its name.
        name: String,
        /// It is a folder (else a file, or something else).
        folder: bool,
        /// A folder drawn expanded.
        expanded: bool,
        /// How deep under its top (0: in it).
        depth: usize,
    },
    /// "N more" after a folder's first [`MAX_ROWS`] rows.
    EntryMore {
        /// Its machine.
        machine: MachineId,
        /// The open pin whose tree it is in, if any.
        pin: Option<PinId>,
        /// The folder.
        folder: String,
        /// How many aren't drawn.
        hidden: usize,
        /// How deep its rows are.
        depth: usize,
    },
    /// What a folder says instead of (or after) its entries: "reading…",
    /// why it couldn't be listed, "showing 10 000 of more", "empty".
    EntryNote {
        /// Its machine.
        machine: MachineId,
        /// The open pin whose tree it is in, if any.
        pin: Option<PinId>,
        /// The folder.
        folder: String,
        /// The words.
        text: Said,
        /// How deep its rows are.
        depth: usize,
    },
    /// Clickable breadcrumb path at the top of a folder browser in Browse mode.
    FolderNav {
        /// Its machine.
        machine: MachineId,
        /// The open pin it belongs to, or none for the machine's browser.
        pin: Option<PinId>,
        /// Current folder in tree notation.
        current: String,
    },
    /// Clickable `"Go to ~"` recovery row shown under a missing non-home folder.
    EntryGoHome {
        /// Its machine.
        machine: MachineId,
        /// The open pin it belongs to, if any.
        pin: Option<PinId>,
        /// How deep its row is.
        depth: usize,
    },
}

impl Row {
    /// What a row of plain words under a machine says: how many of its
    /// terminals aren't drawn, or what it keeps unseen; none for any other
    /// row.
    pub fn note(&self) -> Option<Said> {
        match self {
            Row::More { hidden, .. } => Some(sidebar::more_in_jump(*hidden as u64).into()),
            Row::KeptUnseen { kept, .. } => kept.words(),
            _ => None,
        }
    }
}
