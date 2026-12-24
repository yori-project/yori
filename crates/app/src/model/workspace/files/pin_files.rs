//! A pin's files in the sidebar: a pin's click (or `pin.files`) showing or
//! hiding its folder's tree under it, Jump anywhere's pick of a pin, a
//! folder expanded in a pin's tree, and what keeps the open pins true: the
//! machine's pins changing, and whether its daemon says a pin's folder is
//! there.

use super::super::super::files::{self as f, Refusal, Top};
use super::super::Workspace;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use crate::model::machines::MachineId;
use std::path::{Path, PathBuf};
use yori_client::PinId;
use yori_client::files::Listing;

impl Workspace {
    /// A pin's click, or `pin.files`: its files shown under it, or hidden
    /// once shown. Hiding needs nothing of its machine; showing is refused
    /// while its machine can't be listed or the pin is still being pinned.
    pub fn toggle_pin_files(&mut self, machine: &MachineId, pin: PinId) -> Result<(), Said> {
        self.pin_drawn(machine, pin)?;
        if self.files.trees.get(machine).is_some_and(|t| t.is_open(pin)) {
            self.files.tree(machine).close_pin(pin);
            return Ok(());
        }
        self.open_pin_files(machine, pin)
    }

    /// Jump anywhere's pick of a pin: its files shown (never hidden), then
    /// the pin shown in the sidebar, at the top of its rows. A pick that
    /// can't show them changes nothing.
    pub fn pick_pin(&mut self, machine: &MachineId, pin: PinId) -> Result<(), Said> {
        self.pin_drawn(machine, pin)?;
        if !self.files.trees.get(machine).is_some_and(|t| t.is_open(pin)) {
            self.open_pin_files(machine, pin)?;
        }
        self.reveal_pin(machine, pin);
        Ok(())
    }

    /// Whether `machine` draws pin `pin`.
    fn pin_drawn(&self, machine: &MachineId, pin: PinId) -> Result<(), Said> {
        let shown = self.shown_pins(machine);
        match f::all_pins(&shown).iter().any(|(p, _)| p.id == pin) {
            true => Ok(()),
            false => Err(refusals::unpinned().into()),
        }
    }

    /// Show a closed pin's files: its folder listed, whatever its "missing"
    /// mark says (the answer says what it shows).
    fn open_pin_files(&mut self, machine: &MachineId, pin: PinId) -> Result<(), Said> {
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        let folder = self.kept_pin_folder(machine, pin)?;
        let ask = self.files.toggle_pin(machine, pin, &folder);
        self.ask(ask);
        Ok(())
    }

    /// `folder.toggle` in pin `pin`'s tree: `path` (absolute, or from
    /// home) expanded or collapsed there; the pin's own folder shows or
    /// hides the tree, as the pin's click. Else the pin must be open and
    /// the path in its folder.
    pub fn toggle_pin_folder(&mut self, machine: &MachineId, pin: PinId, path: &str) -> Result<(), Said> {
        self.pin_drawn(machine, pin)?;
        let full = self.full_path(machine, path);
        if full.is_relative() {
            return Err(refusals::folder_unknown().into());
        }
        // The pin's own folder: its tree shown or hidden, as its click.
        if self.kept_pin_folder(machine, pin).is_ok_and(|kept| kept == full) {
            return self.toggle_pin_files(machine, pin);
        }
        let tree = self.files.trees.get(machine);
        let Some((_, folder)) = tree.and_then(|t| t.open_pins().find(|(p, _)| *p == pin)) else {
            let name = self.kept_pin_folder(machine, pin).map(|f| f::pin_name(&f))?;
            return Err(refusals::pin_closed(Theirs::name(name)).into());
        };
        if !full.starts_with(folder) {
            return Err(refusals::not_in_pin(Theirs::path(path), Theirs::name(f::pin_name(Path::new(folder)))).into());
        }
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        let ask = self.files.toggle(machine, Top::Pin(pin), &full.display().to_string());
        self.ask(ask);
        Ok(())
    }

    /// `machine`'s pins as drawn changed: an open pin no longer among them
    /// closes, and what it expanded is forgotten. Only while its daemon's
    /// pins are known: none known closes nothing.
    pub(in super::super) fn close_unpinned(&mut self, machine: &MachineId) {
        if self.machines.get(machine).is_none_or(|m| m.pins.is_none()) {
            return;
        }
        let shown = self.shown_pins(machine);
        let pinned: Vec<PinId> = f::all_pins(&shown).iter().map(|(p, _)| p.id).collect();
        let Some(tree) = self.files.trees.get_mut(machine) else { return };
        let gone: Vec<PinId> = tree.open_pins().map(|(p, _)| p).filter(|p| !pinned.contains(p)).collect();
        for pin in gone {
            tree.close_pin(pin);
        }
    }

    /// The listing of `path` on `machine` came, or why not: each pin whose
    /// folder it is is unmarked when it lists, marked "missing" when its
    /// daemon says it isn't there, and left as it was for any other
    /// refusal.
    pub(super) fn note_missing(&mut self, machine: &MachineId, path: &str, result: &Result<Listing, Refusal>) {
        let Some(tree) = self.files.trees.get(machine) else { return };
        let key = tree.key(path);
        let shown = self.shown_pins(machine);
        let folders: Vec<PathBuf> = f::all_pins(&shown)
            .iter()
            .map(|(p, _)| p.folder.clone())
            .filter(|folder| folder.is_absolute() && tree.key(&folder.display().to_string()) == key)
            .collect();
        for folder in folders {
            let pin = (machine.clone(), folder);
            match result {
                Ok(_) => {
                    self.files.missing.remove(&pin);
                }
                Err(Refusal::NotThere(_)) => {
                    self.files.missing.insert(pin);
                }
                Err(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
