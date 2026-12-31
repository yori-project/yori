//! Single-folder ("Browse") navigation and per-machine default folders on
//! [`Workspace`].

use super::super::super::files::{self as f, Purpose};
use super::super::Workspace;
use crate::language::Said;
use crate::model::machines::MachineId;
use crate::model::settings::FolderMode;
use yori_client::PinId;

impl Workspace {
    /// Configured default starting folder for `machine` in tree notation
    /// (`""` when unset, meaning OS home `~`).
    pub fn default_folder(&self, machine: &MachineId) -> &str {
        self.files.default_homes.get(machine).map(String::as_str).unwrap_or("")
    }

    /// A machine row accepts files in its visible folder, or in its default
    /// folder when the browser is closed.
    pub(crate) fn machine_folder(&self, machine: &MachineId) -> String {
        if self.needs_home(machine) { self.active_folder(machine) } else { self.default_folder(machine).to_string() }
    }

    /// Current root folder displayed for `machine`'s folder browser: the
    /// session's browsed folder if navigated, otherwise the machine's default.
    pub fn active_folder(&self, machine: &MachineId) -> String {
        self.files
            .trees
            .get(machine)
            .and_then(|t| t.browsing.clone())
            .unwrap_or_else(|| self.default_folder(machine).to_string())
    }

    /// Current folder displayed inside an open pin on `machine`: the browsed
    /// folder in Browse mode when navigated, otherwise the pin's own folder.
    pub fn active_pin_folder(&self, machine: &MachineId, pin: PinId) -> Option<String> {
        if self.files.folder_mode == FolderMode::Browse
            && let Some(path) = self.files.trees.get(machine).and_then(|t| t.pin_browsing.get(&pin))
        {
            return Some(path.clone());
        }
        self.pin_folder(machine, pin).ok().map(|f| f.display().to_string())
    }

    /// Update the global sidebar folder mode (`Tree` vs `Browse`). When
    /// switching to `Browse`, ensure every open machine browser and open pin
    /// has its active folder listed.
    pub fn set_folder_mode(&mut self, mode: FolderMode) {
        if self.files.folder_mode == mode {
            return;
        }
        self.files.folder_mode = mode;
        if mode == FolderMode::Browse {
            let owned: Vec<MachineId> = self.machines.owned().map(|m| m.id.clone()).collect();
            for id in owned {
                if self.refused_on(&id).is_some() {
                    continue;
                }
                if self.needs_home(&id) {
                    let current = self.active_folder(&id);
                    let ask = self.files.list(&id, &current, Purpose::Drawn);
                    self.ask(ask);
                }
                let open_pins: Vec<(PinId, String)> = self
                    .files
                    .trees
                    .get(&id)
                    .map(|t| t.open_pins().map(|(p, f)| (p, f.to_string())).collect())
                    .unwrap_or_default();
                for (pin, folder) in open_pins {
                    let current = self.active_pin_folder(&id, pin).unwrap_or(folder);
                    let ask = self.files.list(&id, &current, Purpose::Drawn);
                    self.ask(ask);
                }
            }
        }
    }

    /// Navigate into `path` in `machine`'s folder browser (or an open pin's).
    pub fn browse_open(&mut self, machine: &MachineId, pin: Option<PinId>, path: &str) -> Result<(), Said> {
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        let target = path.to_string();
        match pin {
            Some(pin) => {
                let tree = self.files.tree(machine);
                if !tree.is_open(pin) {
                    return Ok(());
                }
                let pin_root = self.pin_folder(machine, pin).ok().map(|f| f.display().to_string());
                let tree = self.files.tree(machine);
                if pin_root.as_deref() == Some(target.as_str()) {
                    tree.pin_browsing.remove(&pin);
                } else {
                    tree.pin_browsing.insert(pin, target.clone());
                }
            }
            None => {
                if !self.needs_home(machine) {
                    self.files.toggled.insert(machine.clone());
                    self.layout_changed = true;
                }
                let is_default = target == self.default_folder(machine);
                let tree = self.files.tree(machine);
                tree.open = true;
                tree.browsing = if is_default { None } else { Some(target.clone()) };
            }
        }
        let ask = self.files.list(machine, &target, Purpose::Drawn);
        self.ask(ask);
        self.learn_home_if_needed(machine, &target);
        Ok(())
    }

    /// Jump to OS home `~` (used by the `"Go to ~"` recovery action when a
    /// configured default folder does not exist on the machine).
    pub fn browse_go_os_home(&mut self, machine: &MachineId, pin: Option<PinId>) -> Result<(), Said> {
        self.browse_open(machine, pin, "")
    }

    /// If `path` is non-empty and the machine's OS home isn't known yet, also
    /// list `""` once per connection so `~` breadcrumbs and parent navigation
    /// above `~` work seamlessly.
    pub(in super::super) fn learn_home_if_needed(&mut self, machine: &MachineId, path: &str) {
        if path.is_empty() || self.home_of(machine).is_some() || self.refused_on(machine).is_some() {
            return;
        }
        if !self.files.homes_asked.insert(machine.clone()) {
            return;
        }
        if self.files.trees.get(machine).is_some_and(|t| t.listings.get("") == Some(&f::Listed::Reading)) {
            return;
        }
        let ask = self.files.list(machine, "", Purpose::Drawn);
        self.ask(ask);
    }
}
