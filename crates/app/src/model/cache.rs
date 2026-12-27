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

use super::machines::{MachineId, SessionView, Source};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use yori_client::{
    Group, GroupId, Pin, PinId, Pinned, Pins, SessionId, Size, Structure, Terminal, TerminalId, TerminalState,
};

mod disk;
pub mod tab;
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
    pub tabs: Vec<tab::CTab>,
    /// Why its structure couldn't be changed, if it couldn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only: Option<String>,
    /// Whether it was shared, as its machine last said, so
    /// a solo session's tabs are this device's own at launch too, before
    /// its machine answers. Left out by an app from before sessions could
    /// be solo, when every session's tabs were its machine's: read as
    /// shared, the tabs it kept.
    #[serde(default = "kept_by_its_machine")]
    pub shared: bool,
}

/// How a session an older app kept without saying whether it was shared
/// is read: its tabs were its machine's ([`CSession::shared`]).
fn kept_by_its_machine() -> bool {
    true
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

fn state_out(state: &TerminalState) -> (String, Option<u32>) {
    let code = match state {
        TerminalState::Exited { code, .. } => *code,
        _ => None,
    };
    (super::state::terminal_state(state).to_string(), code)
}

fn state_in(state: &str, code: Option<u32>) -> TerminalState {
    match state {
        "exited" => TerminalState::Exited { code, ended_by: None },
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
    pub fn of(machine: &MachineId, name: &str, here: bool, sessions: &[SessionView], pins: Option<&Pins>) -> Cached {
        let sessions = sessions
            .iter()
            .map(|s| CSession {
                id: s.id.as_str().to_string(),
                name: s.name.clone(),
                terminals: s
                    .terminals
                    .iter()
                    .map(|t| {
                        let (state, code) = state_out(&t.state);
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
                tabs: s.structure.tabs.iter().map(tab::tab_out).collect(),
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

    /// The sessions it kept, as the app shows them until their machine
    /// lists them again: no role, and nobody drives or watches anything
    /// (who does is only known live). A tab that doesn't read back is left
    /// out.
    pub fn sessions(&self) -> Vec<SessionView> {
        self.sessions
            .iter()
            .map(|s| {
                let id = SessionId::new(s.id.clone());
                SessionView {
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
                            ports: Vec::new(),
                            mic_ready: false,
                        })
                        .collect(),
                    structure: Structure {
                        tabs: s.tabs.iter().filter_map(tab::tab_in).collect(),
                        read_only: s.read_only.clone(),
                        // Not kept: its daemon says it again once it answers.
                        kept_unseen: 0,
                    },
                    shared: s.shared,
                    source: Source::LaunchCache,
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
        // How many it keeps unseen isn't kept: its daemon says it again
        // once it answers.
        Some(Pins { pinned, read_only: None, kept_unseen: 0 })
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
