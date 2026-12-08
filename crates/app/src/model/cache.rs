//! The launch cache: a copy of each machine's last
//! session list, with each session's structure, and its pins, in
//! `YORI_APP_HOME/machines/<machine>.json`, so a machine that's off at
//! launch doesn't make its tabs vanish from the strip. Shown dimmed and
//! read-only until that machine answers, then replaced whole by what it
//! says. This device's own: no daemon ever reads it.
//!
//! Bounded: at most [`MAX_BYTES`] a machine (sessions left out from the
//! last until it fits; a bigger file is never read) and [`MAX_MACHINES`]
//! machines, the least recently answered dropped first (by when its file
//! was last written). Each file is written atomically and private, on a
//! thread of its own, so the window never waits on the disk.

use super::machines::MachineId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use yori_client::{
    Axis, Group, GroupId, Node, PaneId, Pin, PinId, Pinned, Pins, Ratio, Session, SessionId, Size, SplitId, Structure,
    Tab, TabId, Terminal, TerminalId, TerminalState,
};

mod disk;
mod writer;

pub use disk::{folder, forget, load, write};
pub use writer::Writer;

/// The format this app writes.
pub const VERSION: u32 = 1;
/// The most one machine's file holds.
pub const MAX_BYTES: usize = 1 << 20;
/// The most machines kept.
pub const MAX_MACHINES: usize = 64;

/// One machine, as last heard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cached {
    /// The format version.
    pub version: u32,
    /// Which machine: its id (`MachineId`, 16 hex digits).
    pub machine: String,
    /// Its name.
    pub name: String,
    /// This machine itself.
    pub here: bool,
    /// One that only shares sessions with this home ("Shared with you").
    #[serde(default)]
    pub shared: bool,
    /// Its sessions, in its daemon's order.
    pub sessions: Vec<CSession>,
    /// Its pins, where this home is an Owner of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pins: Option<Vec<CPinned>>,
}

/// A session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CSession {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its terminals.
    pub terminals: Vec<CTerminal>,
    /// Its tabs.
    pub tabs: Vec<CTab>,
    /// Why its structure couldn't be changed, if it couldn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only: Option<String>,
    /// Whether it was shared, as its machine last said, so
    /// a solo session's tabs are this device's own at launch too, before
    /// its machine answers. `None` from a machine before two homes, and in
    /// a file written before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<bool>,
}

/// A terminal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CTerminal {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its program.
    pub command: String,
    /// The title its program set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Its folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
    /// `running`, `exited`, `unreachable`, `lost` or `lost (kept)`.
    pub state: String,
    /// Its exit code, when it exited with one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<u32>,
    /// Kept.
    #[serde(default)]
    pub keep: bool,
}

/// A tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CTab {
    /// Its id (`#` and 16 hex digits).
    pub id: String,
    /// Its panes.
    pub root: CNode,
}

/// A pane or a split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CNode {
    /// A pane.
    Pane {
        /// Its id.
        id: String,
        /// Its terminal's id.
        terminal: String,
    },
    /// A split.
    Split {
        /// Its id.
        id: String,
        /// `right` or `down`.
        axis: String,
        /// The first part's share.
        ratio: f32,
        /// Left or top.
        first: Box<CNode>,
        /// Right or bottom.
        second: Box<CNode>,
    },
}

/// A pin, or a group of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CPinned {
    /// A pin.
    Pin {
        /// Its id.
        id: String,
        /// Its folder there.
        folder: PathBuf,
    },
    /// A group.
    Group {
        /// Its id.
        id: String,
        /// Its name.
        name: String,
        /// Its pins: id and folder.
        pins: Vec<(String, PathBuf)>,
    },
}

/// A tree as written down: the launch cache's, and `layout.json`'s own tabs.
pub(super) fn node_out(node: &Node) -> CNode {
    match node {
        Node::Pane { id, terminal } => CNode::Pane { id: id.to_string(), terminal: terminal.as_str().to_string() },
        Node::Split { id, axis, ratio, first, second } => CNode::Split {
            id: id.to_string(),
            axis: if *axis == Axis::Down { "down" } else { "right" }.into(),
            ratio: ratio.share(),
            first: Box::new(node_out(first)),
            second: Box::new(node_out(second)),
        },
    }
}

/// A tree as read back; `None` for one that isn't one (an id or a ratio that isn't).
pub(super) fn node_in(node: &CNode) -> Option<Node> {
    Some(match node {
        CNode::Pane { id, terminal } => {
            Node::Pane { id: PaneId::parse(id)?, terminal: TerminalId::new(terminal.clone()) }
        }
        CNode::Split { id, axis, ratio, first, second } => Node::Split {
            id: SplitId::parse(id)?,
            axis: if axis == "down" { Axis::Down } else { Axis::Right },
            ratio: Ratio::new(*ratio)?,
            first: Box::new(node_in(first)?),
            second: Box::new(node_in(second)?),
        },
    })
}

fn state_out(state: TerminalState) -> (String, Option<u32>) {
    let code = match state {
        TerminalState::Exited { code } => code,
        _ => None,
    };
    (super::state::terminal_state(state).to_string(), code)
}

fn state_in(state: &str, code: Option<u32>) -> TerminalState {
    match state {
        "exited" => TerminalState::Exited { code },
        "unreachable" => TerminalState::Unreachable,
        "lost" => TerminalState::Lost,
        "lost (kept)" => TerminalState::LostKept,
        _ => TerminalState::Running,
    }
}

impl Cached {
    /// The machine it is.
    pub fn id(&self) -> MachineId {
        MachineId::new(self.machine.clone())
    }

    /// What to keep of `sessions` and `pins` of a machine.
    pub fn of(machine: &MachineId, name: &str, here: bool, sessions: &[Session], pins: Option<&Pins>) -> Cached {
        let sessions = sessions
            .iter()
            .map(|s| CSession {
                id: s.id.as_str().to_string(),
                name: s.name.clone(),
                terminals: s
                    .terminals
                    .iter()
                    .map(|t| {
                        let (state, code) = state_out(t.state);
                        CTerminal {
                            id: t.id.as_str().to_string(),
                            name: t.name.clone(),
                            command: t.command.clone(),
                            title: t.title.clone(),
                            folder: t.folder.clone(),
                            state,
                            code,
                            keep: t.keep,
                        }
                    })
                    .collect(),
                tabs: s.structure.tabs.iter().map(|t| CTab { id: t.id.to_string(), root: node_out(&t.root) }).collect(),
                read_only: s.structure.read_only.clone(),
                shared: s.shared,
            })
            .collect();
        let pins = pins.map(|p| {
            p.pinned
                .iter()
                .map(|p| match p {
                    Pinned::Pin(pin) => CPinned::Pin { id: pin.id.to_string(), folder: pin.folder.clone() },
                    Pinned::Group(g) => CPinned::Group {
                        id: g.id.to_string(),
                        name: g.name.clone(),
                        pins: g.pins.iter().map(|p| (p.id.to_string(), p.folder.clone())).collect(),
                    },
                })
                .collect()
        });
        Cached {
            version: VERSION,
            machine: machine.as_str().to_string(),
            name: name.to_string(),
            here,
            shared: false,
            sessions,
            pins,
        }
    }

    /// The sessions it kept, as the client crate lists them: nobody
    /// drives or watches anything (who does is only known live). A tab
    /// that doesn't read back is left out.
    pub fn sessions(&self) -> Vec<Session> {
        self.sessions
            .iter()
            .map(|s| {
                let id = SessionId::new(s.id.clone());
                Session {
                    id: id.clone(),
                    name: s.name.clone(),
                    terminals: s
                        .terminals
                        .iter()
                        .map(|t| Terminal {
                            id: TerminalId::new(t.id.clone()),
                            session: id.clone(),
                            name: t.name.clone(),
                            folder: t.folder.clone(),
                            command: t.command.clone(),
                            title: t.title.clone(),
                            size: Size::new(80, 24),
                            state: state_in(&t.state, t.code),
                            driver: None,
                            watchers: Vec::new(),
                            keep: t.keep,
                            // Only ever known live.
                            program: None,
                            started_by: None,
                            agent: None,
                            parent: None,
                            conversation: None,
                        })
                        .collect(),
                    structure: Structure {
                        tabs: s
                            .tabs
                            .iter()
                            .filter_map(|t| Some(Tab { id: TabId::parse(&t.id)?, root: node_in(&t.root)? }))
                            .collect(),
                        read_only: s.read_only.clone(),
                    },
                    // Not kept: its daemon says it again once it answers.
                    role: None,
                    shared: s.shared,
                }
            })
            .collect()
    }

    /// The pins it kept.
    pub fn pins(&self) -> Option<Pins> {
        let pinned = self
            .pins
            .as_ref()?
            .iter()
            .filter_map(|p| match p {
                CPinned::Pin { id, folder } => Some(Pinned::Pin(Pin { id: PinId::parse(id)?, folder: folder.clone() })),
                CPinned::Group { id, name, pins } => Some(Pinned::Group(Group {
                    id: GroupId::parse(id)?,
                    name: name.clone(),
                    pins: pins
                        .iter()
                        .filter_map(|(id, folder)| Some(Pin { id: PinId::parse(id)?, folder: folder.clone() }))
                        .collect(),
                })),
            })
            .collect();
        Some(Pins { pinned, read_only: None })
    }

    /// As written: within [`MAX_BYTES`], leaving sessions out from the
    /// last (those with no tabs first) until it fits.
    pub fn encode(&self) -> Vec<u8> {
        let mut this = self.clone();
        loop {
            let bytes = serde_json::to_vec(&this).unwrap_or_default();
            if bytes.len() <= MAX_BYTES {
                return bytes;
            }
            match this.sessions.iter().rposition(|s| s.tabs.is_empty()) {
                Some(i) => {
                    this.sessions.remove(i);
                }
                None if this.sessions.pop().is_some() => {}
                None => {
                    this.pins = None;
                    return serde_json::to_vec(&this).unwrap_or_default();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
