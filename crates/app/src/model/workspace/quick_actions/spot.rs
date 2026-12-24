//! Where a quick action is pressed: a sidebar row or the new-tab menu, and
//! what that place gives it to work on.

use super::super::Workspace;
use crate::model::files::{InTree, pin_name};
use crate::model::machines::MachineId;
use crate::model::quick_actions::Surface;
use std::path::{Path, PathBuf};
use yori_client::PinId;

/// A sidebar row with quick actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionRow {
    /// A pin's.
    Pin {
        /// Its machine.
        machine: MachineId,
        /// The pin.
        pin: PinId,
    },
    /// A folder's or a file's in a tree.
    Entry {
        /// Where it is.
        at: InTree,
        /// It is a folder.
        folder: bool,
    },
}

impl ActionRow {
    /// The surface whose list it shows.
    pub fn surface(&self) -> Surface {
        match self {
            ActionRow::Pin { .. } => Surface::Pin,
            ActionRow::Entry { folder: true, .. } => Surface::Folder,
            ActionRow::Entry { folder: false, .. } => Surface::File,
        }
    }

    /// Its machine.
    pub fn machine(&self) -> &MachineId {
        match self {
            ActionRow::Pin { machine, .. } => machine,
            ActionRow::Entry { at, .. } => &at.machine,
        }
    }
}

/// A place a quick action is pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PressedAt {
    /// A sidebar row.
    Row(ActionRow),
    /// The new-tab menu open for this machine.
    NewTabMenu(MachineId),
}

impl PressedAt {
    /// The machine it is about.
    pub fn machine(&self) -> &MachineId {
        match self {
            PressedAt::Row(row) => row.machine(),
            PressedAt::NewTabMenu(machine) => machine,
        }
    }
}

/// What a row gives a quick action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RowSpot {
    /// Which surface it is on.
    pub surface: Surface,
    /// Its name, as the row says it.
    pub name: String,
    /// The pin's folder, or the entry, there: as the row has it, so from
    /// home while where home is isn't known.
    pub path: PathBuf,
    /// The folder a terminal opens in, or why there is none: the row's own,
    /// or the one holding its file.
    pub folder: Result<PathBuf, String>,
}

impl RowSpot {
    /// What a quick action that works on a folder is about, in words.
    pub fn folder_words(&self) -> String {
        match self.surface {
            Surface::File => format!("the folder of {}", self.name),
            _ => self.name.clone(),
        }
    }
}

/// What a place gives a quick action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Spot {
    /// The machine.
    pub machine: MachineId,
    /// Its name.
    pub on: String,
    /// The row; none for the new-tab menu, which has the focused pane.
    pub row: Option<RowSpot>,
}

impl Workspace {
    /// What `at` gives a quick action; none for a pin that is gone.
    pub(super) fn spot(&self, at: &PressedAt) -> Option<Spot> {
        let row = match at {
            PressedAt::Row(ActionRow::Pin { machine, pin }) => Some(self.pin_spot(machine, *pin)?),
            PressedAt::Row(ActionRow::Entry { at, folder }) => Some(self.entry_spot(at, *folder)),
            PressedAt::NewTabMenu(_) => None,
        };
        let machine = at.machine().clone();
        let on = self.machine_view(&machine).map(|m| m.name.clone()).unwrap_or_default();
        Some(Spot { machine, on, row })
    }

    fn pin_spot(&self, machine: &MachineId, pin: PinId) -> Option<RowSpot> {
        let shown = self.shown_pins(machine);
        let (kept, _) = crate::model::files::all_pins(&shown).into_iter().find(|(p, _)| p.id == pin)?;
        let (name, path) = (pin_name(&kept.folder), kept.folder.clone());
        Some(RowSpot { surface: Surface::Pin, name, path, folder: self.pin_folder(machine, pin) })
    }

    fn entry_spot(&self, at: &InTree, is_folder: bool) -> RowSpot {
        let path = self.full_path(&at.machine, &at.path);
        let opens = if is_folder { Some(path.as_path()) } else { path.parent() };
        let folder = opens.filter(|f| f.is_absolute()).map(Path::to_path_buf);
        let unknown = || "where that folder is isn't known yet: its machine's folders aren't listed".to_string();
        let surface = if is_folder { Surface::Folder } else { Surface::File };
        RowSpot { surface, name: pin_name(&path), folder: folder.ok_or_else(unknown), path }
    }
}
