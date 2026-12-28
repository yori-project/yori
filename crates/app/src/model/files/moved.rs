//! What a machine's trees keep of a folder that was deleted, renamed or moved
//! from this app: what was expanded in it closes, or stays so under its new
//! name.

use super::{Ask, Expansion, Files, Listed, Purpose, Top, Tree};
use crate::model::machines::MachineId;
use std::path::Path;

impl Files {
    /// The folder at `path` of `machine` was deleted: every folder expanded at
    /// or under it, in any tree, collapses, and its listings are forgotten.
    pub fn deleted(&mut self, machine: &MachineId, path: &str) {
        let tree = self.tree(machine);
        let gone = tree.key(path);
        tree.collapse_gone(&gone);
        tree.forget_listings(&gone);
    }

    /// The folder at `from` of `machine` is at `to` now: the folders expanded
    /// at or under it are expanded there. What to ask for, to draw them.
    pub fn renamed(&mut self, machine: &MachineId, from: &str, to: &str) -> Vec<Ask> {
        let tree = self.tree(machine);
        let (from, to) = (tree.key(from), tree.key(to));
        let moved = tree.move_expanded(&from, &to);
        tree.forget_listings(&from);
        moved.iter().filter_map(|folder| self.list(machine, folder, Purpose::Drawn)).collect()
    }
}

impl Tree {
    /// Expand each folder expanded at or under the one keyed `from` at its
    /// place under `to` instead; one that left the tree it was in collapses.
    /// Their paths now.
    fn move_expanded(&mut self, from: &str, to: &str) -> Vec<String> {
        let mut moved = Vec::new();
        let expanded = std::mem::take(&mut self.expanded);
        let pins: Vec<_> = expanded.iter().filter_map(open_pin).collect();
        for e in expanded {
            let Expansion::Folder { top, path } = &e else {
                self.expanded.push(e);
                continue;
            };
            let key = self.key(path);
            let Ok(rest) = Path::new(&key).strip_prefix(from) else {
                self.expanded.push(e);
                continue;
            };
            let now = if rest.as_os_str().is_empty() { Path::new(to).to_path_buf() } else { Path::new(to).join(rest) };
            let drawn = match top {
                Top::Home => now.is_relative().then_some(now),
                // A pin's tree draws absolute paths.
                Top::Pin(pin) => {
                    let full = self.home.as_ref().map_or(now.clone(), |home| home.join(&now));
                    pins.iter().any(|(p, folder)| p == pin && full.starts_with(folder)).then_some(full)
                }
            };
            if let Some(path) = drawn.map(|p| p.display().to_string()) {
                moved.push(path.clone());
                self.expanded.push(Expansion::Folder { top: *top, path });
            }
        }
        moved
    }

    /// Forget the listings of the folder keyed `gone` and of those under it,
    /// but for one asked for and not answered.
    fn forget_listings(&mut self, gone: &str) {
        self.listings.retain(|key, listed| *listed == Listed::Reading || !Path::new(key).starts_with(gone));
        self.all_rows.retain(|key| !Path::new(key).starts_with(gone));
    }
}

fn open_pin(e: &Expansion) -> Option<(yori_client::PinId, String)> {
    match e {
        Expansion::Pin { pin, folder } => Some((*pin, folder.clone())),
        Expansion::Folder { .. } => None,
    }
}
