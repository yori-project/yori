//! Files: each machine's folder tree in the
//! sidebar, viewer tabs, and pins with their groups and quick actions,
//! as the window's model. Every listing and read is asked of the file's
//! machine's daemon, which decides who may: the app offers files
//! only on machines this home is an Owner of, and says so for the rest.

mod browse;
mod commands;
pub mod entry_path;
mod inline_entry;
mod moves;
mod open;
pub mod ops;
mod ops_notice;
mod pin_files;
mod pins;
pub mod sidebar_menu;
mod viewer_tabs;
mod viewer_work;

#[cfg(test)]
mod ops_tests;

pub use ops::{DropOutcome, FileOpEffect, FileOpError, FileOpNotice};
pub use sidebar_menu::{SidebarMenu, SidebarMenuAction, SidebarMenuItem, SidebarMenuTarget};

use super::super::files::{self as f, Ask, Asker, Purpose, Refusal};
use super::reveal::ScrolledList;
use super::*;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use crate::model::blocks::Block;
use std::path::Path;
pub(super) use viewer_tabs::give_read;
pub use viewer_work::{ViewerJob, ViewerMade, ViewerWork, ViewerWorkDone};
use yori_client::files::{Listing, Stamp};

/// What a read of a viewer's file gave, made ready off the window's
/// thread (the bridge's): its path there, its stamp and its text, or no
/// text when the stamp says it's what the viewer shows already.
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    /// Its path there, as resolved.
    pub file: PathBuf,
    /// Its stamp.
    pub stamp: Stamp,
    /// Its text, or `None`: unchanged since the stamp the read was asked with.
    pub doc: Option<super::super::viewer::Doc>,
}

/// A saved file's resolved path, new stamp, and size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenFile {
    /// Its path there, as resolved.
    pub file: PathBuf,
    /// Its new stamp on disk.
    pub stamp: Stamp,
    /// Its size in bytes.
    pub size: u64,
}

/// Why saving an edited file failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteError {
    /// Reason from the daemon or transport.
    pub message: Said,
    /// Whether the daemon refused because the file changed on disk since read.
    pub changed_on_disk: bool,
}

/// A path as a command gives it, as the tree keeps it: from home, with
/// no `~/` (`~` alone is home, ""), or absolute.
pub fn tree_path(path: &str) -> String {
    let p = path.trim();
    let p = p.strip_prefix("~/").unwrap_or(p);
    let p = if p == "~" || p == "." { "" } else { p };
    p.trim_end_matches('/').to_string()
}

impl Workspace {
    // ---- which machines have files ----

    /// The machine `who` names, if this home is an Owner of it: only
    /// an Owner browses a machine's files; the daemon refuses anyone else.
    pub(super) fn owned_machine(&self, who: &str) -> Result<MachineId, Said> {
        let m = self.machines.find(who)?;
        if m.is_shared() {
            return Err(refusals::only_owner_files(Theirs::name(&m.name)).into());
        }
        Ok(m.id.clone())
    }

    /// Whether `machine`'s folder tree is shown in the sidebar: once shown
    /// by its folders button, this machine's too (its home's listing would push
    /// the other machines down).
    pub fn folders_shown(&self, machine: &MachineId) -> bool {
        let owned = self.machines.get(machine).is_some_and(|m| !m.is_shared());
        owned && self.files.toggled.contains(machine)
    }

    /// A files list needs home independently of the saved machine toggle.
    pub(super) fn sync_file_lists(&mut self) {
        let visible = self
            .windows()
            .any(|(id, state)| state.tree.is_some() && self.placement_of(id).is_some_and(|p| p.places().shows_files()));
        if self.files.list_visible == visible {
            return;
        }
        self.files.list_visible = visible;
        let machines: Vec<_> = self.machines.visible_owned().map(|m| m.id.clone()).collect();
        for machine in machines {
            self.sync_tree(&machine);
        }
    }

    pub(super) fn needs_home(&self, machine: &MachineId) -> bool {
        self.folders_shown(machine)
            || (self.files.list_visible && self.machines.visible_owned().any(|m| &m.id == machine))
    }

    pub(super) fn sync_tree(&mut self, machine: &MachineId) {
        let shown = self.needs_home(machine);
        let open = self.files.trees.get(machine).is_some_and(|t| t.open);
        if shown == open || (shown && self.refused_on(machine).is_some()) {
            return;
        }
        if !shown {
            self.files.tree(machine).open = false;
            return;
        }
        self.files.tree(machine).open = true;
        let root = self.active_folder(machine);
        let ask = self.files.list(machine, &root, Purpose::Drawn);
        self.ask(ask);
        self.learn_home_if_needed(machine, &root);
    }

    /// Send a listing the files model says to ask for, for the sidebar.
    fn ask(&mut self, ask: Option<Ask>) {
        if let Some(Ask { machine, path }) = ask {
            self.effects.push(Effect::ListFolder { machine, path, asker: Asker::Sidebar });
        }
    }

    /// `path` (from the tree) of `machine` as an absolute path there, where
    /// its home is known (this machine's, or listed); else as it is.
    pub fn full_path(&self, machine: &MachineId, path: &str) -> PathBuf {
        let p = Path::new(path);
        if p.is_absolute() {
            return p.to_path_buf();
        }
        match self.home_of(machine) {
            Some(h) if path.is_empty() => h.to_path_buf(),
            Some(h) => h.join(p),
            None => p.to_path_buf(),
        }
    }

    /// `machine`'s home folder, where the app knows it: as its daemon
    /// resolved it in listing its folder tree's `~`, else this machine's
    /// own `HOME` for this machine. Nothing else says another machine's
    /// home (no hello or machine state carries it).
    pub fn home_of(&self, machine: &MachineId) -> Option<&Path> {
        self.files
            .trees
            .get(machine)
            .and_then(|t| t.home.as_deref())
            .or_else(|| (machine == self.machines.local_id()).then_some(self.home.as_deref()).flatten())
    }

    /// `pane` (re)attached: when the app doesn't know its machine's home
    /// yet, ask that machine for its `~` listing, once a connection, so
    /// the pane bar can show its folder from `~`. Only on a machine this home
    /// is an Owner of, as the folder tree's own listings are: never a shared
    /// session's. It goes through the tree's bounds and expands or shows
    /// nothing.
    pub(super) fn learn_home(&mut self, pane: PaneId) {
        let Some(p) = self.panes.get(&pane) else { return };
        let machine = p.machine.clone();
        let owner = self.machines.get(&machine).is_some_and(|m| !m.is_shared())
            && self.role_in_pane(p).is_none_or(|r| r == yori_client::Role::Owner);
        if !owner || self.home_of(&machine).is_some() || self.refused_on(&machine).is_some() {
            return;
        }
        if !self.files.homes_asked.insert(machine.clone()) {
            return;
        }
        // The tree is reading it already: its answer says where home is.
        if self.files.trees.get(&machine).is_some_and(|t| t.listings.get("") == Some(&f::Listed::Reading)) {
            return;
        }
        let ask = self.files.list(&machine, "", Purpose::Drawn);
        self.ask(ask);
    }

    // ---- the tree ----

    /// A folder's listing came, or why not, for `asker`: a worktrees
    /// tab's goes to that tab; the sidebar's is taken in, says whether a
    /// pin's folder is missing, and the next waiting one is asked for.
    pub fn on_listed(&mut self, machine: &MachineId, path: &str, asker: Asker, result: Result<Listing, Refusal>) {
        // A late answer from a machine no longer listed (forgotten): its tree
        // is gone, and isn't made again.
        if self.machines.get(machine).is_none() {
            return;
        }
        if let Asker::Worktrees(pane) = asker {
            return self.on_worktree_listed(pane, machine, path, result);
        }
        self.note_missing(machine, path, &result);
        let next = self.files.listed(machine, path, result);
        self.ask(next);
    }

    /// The window gained focus, or "Refresh": every expanded folder on
    /// screen (or all of them, `all`) is read again, never on a timer.
    pub(super) fn read_folders_again(&mut self, on_screen: bool) {
        let shown: Vec<MachineId> = self.machines.owned().map(|m| m.id.clone()).collect();
        let visible = on_screen.then(|| self.folders_on_screen());
        for id in shown {
            let pins_open = self.files.trees.get(&id).is_some_and(|t| t.open_pins().next().is_some());
            if !(self.needs_home(&id) || pins_open) || self.refused_on(&id).is_some() {
                continue;
            }
            let only = visible.as_ref().map(|v| v.get(&id).cloned().unwrap_or_default());
            self.read_again(&id, only.as_ref());
            if self.needs_home(&id) {
                self.sync_tree(&id);
                self.check_pins(&id);
            }
        }
    }

    /// Read `machine`'s shown trees again, the folders of `only` (by key)
    /// if given: its folder tree's and each open pin's.
    pub(super) fn read_again(&mut self, machine: &MachineId, only: Option<&BTreeSet<String>>) {
        let root = self.active_folder(machine);
        for key in self.files.to_read_again(machine, &root, only) {
            let ask = self.files.list(machine, &key, Purpose::Drawn);
            self.ask(ask);
        }
    }

    /// The folders whose rows are on screen now, by machine, each by its
    /// key: an entry's folder, an open folder itself, an open pin's
    /// folder, and the folder a note row speaks for.
    fn folders_on_screen(&self) -> BTreeMap<MachineId, BTreeSet<String>> {
        let mut out: BTreeMap<MachineId, BTreeSet<String>> = BTreeMap::new();
        for list in self.scrolled_lists(&self.list_ids(&[Block::Machines, Block::Files])) {
            for (machine, folders) in self.folders_in_view(&list) {
                out.entry(machine).or_default().extend(folders);
            }
        }
        out
    }

    /// Those of [`Workspace::folders_on_screen`] in the list `list`.
    fn folders_in_view(&self, list: &ScrolledList) -> BTreeMap<MachineId, BTreeSet<String>> {
        use super::super::sidebar::Row;
        let top = self.win().scroll_of(&list.id);
        let bottom = top + list.view;
        let parent = |path: &str| Path::new(path).parent().map(|p| p.display().to_string()).unwrap_or_default();
        let mut out: BTreeMap<MachineId, BTreeSet<String>> = BTreeMap::new();
        for p in list.rows.placed.iter().filter(|p| p.y + p.h > top && p.y < bottom) {
            let (machine, folders) = match &p.row {
                Row::FolderNav { machine, current, .. } => (machine, vec![current.clone()]),
                Row::Entry { machine, path, folder: true, expanded: true, .. } => {
                    (machine, vec![path.clone(), parent(path)])
                }
                Row::Entry { machine, path, .. } => (machine, vec![parent(path)]),
                Row::EntryNote { machine, folder, .. } => (machine, vec![folder.clone()]),
                Row::Pin { machine, folder, open: true, .. } => (machine, vec![folder.display().to_string()]),
                _ => continue,
            };
            let Some(tree) = self.files.trees.get(machine) else { continue };
            out.entry(machine.clone()).or_default().extend(folders.iter().map(|f| tree.key(f)));
        }
        out
    }

    /// Whether each of `machine`'s pins drawn still exists: its folder
    /// listed as a check (bounded as every listing is, and the first to
    /// give way), unless an open pin draws it; one its daemon says isn't
    /// there says "missing".
    fn check_pins(&mut self, machine: &MachineId) {
        if self.refused_on(machine).is_some() {
            return;
        }
        let shown = self.shown_pins(machine);
        let tree = self.files.tree(machine);
        let drawn: BTreeSet<String> = tree.open_pins().map(|(_, folder)| tree.key(folder)).collect();
        let folders: Vec<String> = f::all_pins(&shown)
            .iter()
            .filter(|(p, _)| p.folder.is_absolute())
            .filter_map(|(p, _)| p.folder.to_str().map(str::to_string))
            .filter(|folder| !drawn.contains(&tree.key(folder)))
            .take(f::QUEUED)
            .collect();
        for folder in folders {
            let ask = self.files.list(machine, &folder, Purpose::Check);
            self.ask(ask);
        }
    }
}

#[cfg(test)]
mod tests;
