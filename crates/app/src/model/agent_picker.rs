//! First-click preferred agent picker: opened when clicking a pin's or
//! folder's quick agent button while no favourite agent is set yet and
//! multiple catalog agents are installed on that machine. Choosing an agent
//! saves it as `agent` in `settings.toml` and immediately starts it in that
//! folder.

use super::machines::MachineId;
use std::path::PathBuf;

/// Something clickable on the preferred agent picker card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// Outside the card: cancels without starting anything.
    Outside,
    /// The card itself.
    Card,
    /// Close `✕` button.
    Close,
    /// An installed agent row, by index in the picker's list.
    Pick(usize),
    /// Use the most-used agent automatically without asking again.
    MostUsed,
}

/// The modal preferred agent picker state while open in a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentPicker {
    /// The machine the folder belongs to.
    pub machine: MachineId,
    /// The folder the quick agent button opened the picker for.
    pub folder: PathBuf,
    /// The folder's display name.
    pub pin_name: String,
    /// The machine's display name.
    pub machine_name: String,
    /// Highlighted row index for keyboard navigation.
    pub selected: usize,
}

impl AgentPicker {
    /// A picker opened for `folder` on `machine`.
    pub fn new(machine: MachineId, folder: PathBuf, pin_name: String, machine_name: String) -> AgentPicker {
        AgentPicker { machine, folder, pin_name, machine_name, selected: 0 }
    }

    /// Move the highlighted row by `delta`, clamped within `count`.
    pub fn step(&mut self, delta: isize, count: usize) {
        if count == 0 {
            self.selected = 0;
            return;
        }
        let next = self.selected as isize + delta;
        self.selected = next.clamp(0, (count - 1) as isize) as usize;
    }
}
