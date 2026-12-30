//! Per-machine default starting folder in Settings → Machines: editable on
//! this machine and every owned machine, stored locally in `window-state.json`
//! and defaulting to `~`.

use super::super::Workspace;
use super::card_fields::Applied;
use super::{CardField, CardLine};
use crate::language::Said;
use crate::language::messages::{machines, refusals, settings};
use crate::model::files::{Purpose, display_folder, normalize_default_folder};
use crate::model::machines::{MachineId, MachineView};

impl Workspace {
    /// Whether `m`'s default folder can be edited in Settings → Machines.
    pub fn can_edit_default_folder(&self, m: &MachineView) -> Result<(), Said> {
        if m.is_shared() {
            return Err(refusals::only_owner_files(crate::language::Theirs::name(&m.name)).into());
        }
        if &m.id == self.machines.local_id() && self.machines.remote_only {
            return Err(refusals::only_owner_files(crate::language::Theirs::name(&m.name)).into());
        }
        Ok(())
    }

    /// Initial text placed into the default folder field when editing begins.
    pub(super) fn default_folder_field_initial(&self, machine: &MachineId) -> String {
        let configured = self.default_folder(machine);
        if configured.is_empty() { String::new() } else { display_folder(configured) }
    }

    /// Whether `machine` has a non-default (non-`~`) starting folder configured.
    pub fn default_folder_is_custom(&self, machine: &MachineId) -> bool {
        !self.default_folder(machine).is_empty()
    }

    /// Apply a local folder chosen in the OS folder picker as `machine`'s
    /// default starting folder.
    pub fn set_default_folder_from_path(&mut self, machine: &MachineId, path: &std::path::Path) -> Result<(), Said> {
        let m = self.machines.get(machine).ok_or_else(refusals::no_longer_dialed)?;
        self.can_edit_default_folder(m)?;
        let formatted = match self.home.as_deref().and_then(|h| path.strip_prefix(h).ok()) {
            Some(rel) if rel.as_os_str().is_empty() => String::new(),
            Some(rel) => format!("~/{}", rel.display()),
            None => path.display().to_string(),
        };
        let _ = self.apply_default_folder(machine, &formatted)?;
        Ok(())
    }

    /// Apply a typed default folder path from `machine`'s card field.
    pub(super) fn apply_default_folder(&mut self, machine: &MachineId, raw: &str) -> Result<Applied, Said> {
        let normalized = match normalize_default_folder(raw) {
            Ok(path) => path,
            Err(why) => {
                self.machine_settings.card(machine).default_folder = CardLine::refused(why.clone());
                return Err(why);
            }
        };
        if normalized == self.default_folder(machine) {
            self.machine_settings.card(machine).default_folder = None;
            return Ok(Applied::Unchanged);
        }
        self.apply_normalized_default_folder(machine, normalized);
        Ok(Applied::Unchanged)
    }

    /// Reset `machine`'s default folder back to `~`.
    pub fn reset_default_folder(&mut self, machine: &MachineId) -> Result<(), Said> {
        self.uncopy();
        let m = self.machines.get(machine).ok_or_else(refusals::no_longer_dialed)?;
        self.can_edit_default_folder(m)?;
        if self
            .machine_settings
            .typing
            .as_ref()
            .is_some_and(|t| &t.machine == machine && t.field == CardField::DefaultFolder)
        {
            self.machine_settings.typing = None;
        }
        if self.default_folder(machine).is_empty() {
            return Ok(());
        }
        self.apply_normalized_default_folder(machine, String::new());
        Ok(())
    }

    fn apply_normalized_default_folder(&mut self, machine: &MachineId, normalized: String) {
        let reset = normalized.is_empty();
        if reset {
            self.files.default_homes.remove(machine);
        } else {
            self.files.default_homes.insert(machine.clone(), normalized.clone());
        }
        if let Some(tree) = self.files.trees.get_mut(machine) {
            tree.browsing = None;
        }
        self.layout_changed = true;
        if self.folders_shown(machine) && self.refused_on(machine).is_none() {
            let ask = self.files.list(machine, &normalized, Purpose::Drawn);
            if let Some(ask) = ask {
                self.effects.push(super::super::Effect::ListFolder {
                    machine: ask.machine,
                    path: ask.path,
                    asker: crate::model::files::Asker::Sidebar,
                });
            }
            self.learn_home_if_needed(machine, &normalized);
        }
        let msg =
            if reset { CardLine::done(machines::default_folder_reset()) } else { CardLine::done(settings::saved()) };
        self.machine_settings.card(machine).default_folder = msg;
    }
}
