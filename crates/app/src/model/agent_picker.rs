//! First-click preferred agent picker: opened when clicking a pin's quick
//! agent button while no favourite agent is set yet and multiple catalog
//! agents are installed on that machine. Choosing an agent saves it as
//! `agent` in `settings.toml` and immediately starts it in the pin's folder.

use super::machines::MachineId;
use yori_client::PinId;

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
    /// The machine the pin belongs to.
    pub machine: MachineId,
    /// The pin whose quick agent button opened the picker.
    pub pin: PinId,
    /// The pin's display name.
    pub pin_name: String,
    /// The machine's display name.
    pub machine_name: String,
    /// Highlighted row index for keyboard navigation.
    pub selected: usize,
}

impl AgentPicker {
    /// A picker opened for `pin` on `machine`.
    pub fn new(machine: MachineId, pin: PinId, pin_name: String, machine_name: String) -> AgentPicker {
        AgentPicker { machine, pin, pin_name, machine_name, selected: 0 }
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
