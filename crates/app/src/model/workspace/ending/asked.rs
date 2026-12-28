//! A close as the person asked for it, by what stays the same between two
//! runs of the app: what `window-state.json` keeps of it until it is done.

use super::super::super::layout::WindowId;
use super::super::super::machines::{MachineId, Place};
use super::super::super::persist::SavedClose;
use super::OnRefusal;
use yori_client::{PaneId as SPaneId, SessionId, TerminalId};
use yori_proto::keeping::OtherKeys;

/// A close that ends its terminal, asked for and not done yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct AskedClose {
    /// The session its panes are in.
    pub place: Place,
    /// The terminal it ends. Its machine gives no other this id, so it can't
    /// be taken for one that came later.
    pub terminal: TerminalId,
    /// The panes it closes, all showing that terminal.
    pub panes: Vec<SPaneId>,
    /// The window they were in, for one that comes back.
    pub window: Option<WindowId>,
    /// What a refusal does in this run.
    pub on_refusal: OnRefusal,
}

impl AskedClose {
    /// The terminal's machine.
    pub fn machine(&self) -> &MachineId {
        &self.place.machine
    }

    /// The close `saved` keeps, if this release can read which panes it is
    /// of.
    pub fn read(saved: &SavedClose) -> Option<AskedClose> {
        let panes: Option<Vec<SPaneId>> = saved.panes.iter().map(|p| SPaneId::parse(p)).collect();
        Some(AskedClose {
            place: Place::new(MachineId::new(saved.machine.clone()), SessionId::new(saved.session.clone())),
            terminal: TerminalId::new(saved.terminal.clone()),
            panes: panes?,
            window: saved.window.as_deref().and_then(WindowId::parse),
            on_refusal: if saved.keeps_running { OnRefusal::KeepRunning } else { OnRefusal::BringBack },
        })
    }

    /// As `window-state.json` keeps it.
    pub fn saved(&self) -> SavedClose {
        SavedClose {
            machine: self.place.machine.as_str().to_string(),
            session: self.place.session.as_str().to_string(),
            terminal: self.terminal.as_str().to_string(),
            panes: self.panes.iter().map(ToString::to_string).collect(),
            window: self.window.map(|w| w.to_string()),
            keeps_running: self.on_refusal == OnRefusal::KeepRunning,
            other: OtherKeys::default(),
        }
    }
}
