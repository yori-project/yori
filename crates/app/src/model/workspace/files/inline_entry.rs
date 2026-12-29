//! Making room in the sidebar for a new entry's field: the folder it goes in
//! is shown open.

use super::super::Workspace;
use crate::model::files::Top;
use crate::model::machines::MachineId;
use crate::model::settings::FolderMode;
use yori_client::PinId;

impl Workspace {
    /// Show what is in the folder `parent` of `machine`'s own tree, or of the
    /// tree of its open or closed `pin`: opened if it isn't, and never closed.
    pub fn show_in_folder(&mut self, machine: &MachineId, pin: Option<PinId>, parent: &str) {
        let shown = match pin {
            Some(pin) => self.show_in_pin(machine, pin, parent),
            None => self.show_in_home(machine, parent),
        };
        if let Err(why) = shown {
            self.say(why);
        }
    }

    fn show_in_pin(&mut self, machine: &MachineId, pin: PinId, parent: &str) -> Result<(), super::Said> {
        if !self.files.tree(machine).is_open(pin) {
            self.toggle_pin_files(machine, pin)?;
        }
        if self.files.folder_mode == FolderMode::Browse {
            return self.browse_open(machine, Some(pin), parent);
        }
        // The pin's own folder is open with the pin.
        let is_root = self.pin_folder(machine, pin)? == self.full_path(machine, parent);
        if !is_root && !self.files.tree(machine).is_expanded(Top::Pin(pin), parent) {
            self.toggle_pin_folder(machine, pin, parent)?;
        }
        Ok(())
    }

    fn show_in_home(&mut self, machine: &MachineId, parent: &str) -> Result<(), super::Said> {
        if self.files.folder_mode == FolderMode::Browse {
            return self.browse_open(machine, None, parent);
        }
        if !self.folders_shown(machine) {
            self.toggle_folder(machine, "")?;
        }
        let root = self.active_folder(machine);
        if parent != root && !self.files.tree(machine).is_expanded(Top::Home, parent) {
            self.toggle_folder(machine, parent)?;
        }
        Ok(())
    }
}
