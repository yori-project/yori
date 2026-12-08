//! Files: each machine's folder tree in the
//! sidebar, viewer tabs, and pins with their groups and quick actions,
//! as the window's model. Every listing and read is asked of the file's
//! machine's daemon, which decides who may: the app offers files
//! only on machines this home is an Owner of, and says so for the rest.

mod pins;
mod viewer_tabs;

use super::super::files::{self as f, Ask};
use super::*;
use std::path::Path;
pub(super) use viewer_tabs::give_read;
use yori_client::files::{Listing, Stamp};
use yori_client::{PinEdit, PinItem};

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
    pub(super) fn owned_machine(&self, who: &str, what: &str) -> Result<MachineId, String> {
        let m = self.machines.find(who)?;
        if m.is_shared() {
            return Err(format!("only an owner of {} {what} its files", m.name));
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

    /// The folders button shows home's contents directly, with no "~ (all
    /// folders)" row: while `machine`'s folders are shown its
    /// tree is open (home listed, once it can be); hidden, it's closed.
    pub(super) fn sync_tree(&mut self, machine: &MachineId) {
        let shown = self.folders_shown(machine);
        let open = self.files.trees.get(machine).is_some_and(|t| t.open);
        if shown == open || (shown && self.refused_on(machine).is_some()) {
            return;
        }
        let ask = self.files.toggle(machine, "");
        self.ask(ask);
    }

    /// Send a listing the files model says to ask for.
    fn ask(&mut self, ask: Option<Ask>) {
        if let Some(Ask { machine, path }) = ask {
            self.effects.push(Effect::ListFolder { machine, path });
        }
    }

    /// What the file commands do (`Workspace::run` says their refusals).
    pub(super) fn files_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        let arg = |i: usize, what: &str| args.get(i).cloned().ok_or_else(|| format!("`{}` needs {what}", command.id()));
        match command {
            Command::ToggleFolders => {
                let id = self.owned_machine(&arg(0, "a machine")?, "browses")?;
                if !self.files.toggled.remove(&id) {
                    self.files.toggled.insert(id.clone());
                }
                // Shown under a machine that's collapsed: it expands.
                if self.folders_shown(&id) && self.machines.collapsed.remove(&id) {
                    self.keep_machines();
                }
                if self.folders_shown(&id) {
                    self.check_pins(&id);
                }
                self.sync_tree(&id);
                self.layout_changed = true;
                Ok(())
            }
            Command::ToggleFolder => {
                let id = self.owned_machine(&arg(0, "a machine")?, "browses")?;
                if let Some(why) = self.refused_on(&id) {
                    return Err(why);
                }
                let path = tree_path(args.get(1).map(String::as_str).unwrap_or(""));
                // Home itself is the folders button.
                if path.is_empty() {
                    return self.files_command(Command::ToggleFolders, &args[..1]);
                }
                if !self.folders_shown(&id) {
                    self.files.toggled.insert(id.clone());
                    self.layout_changed = true;
                }
                // Expanding one opens home too: the folders are shown.
                self.sync_tree(&id);
                let ask = self.files.toggle(&id, &path);
                self.ask(ask);
                Ok(())
            }
            Command::ToggleHidden => {
                let id = self.owned_machine(&arg(0, "a machine")?, "browses")?;
                let tree = self.files.tree(&id);
                tree.hidden = !tree.hidden;
                self.layout_changed = true;
                Ok(())
            }
            Command::RefreshFolders => {
                self.read_folders_again(false);
                Ok(())
            }
            Command::OpenFile => {
                let id = self.owned_machine(&arg(0, "a machine")?, "reads")?;
                self.open_file(&id, &tree_path(&arg(1, "a file's path")?))
            }
            Command::CopyPath => {
                let id = self.owned_machine(&arg(0, "a machine")?, "browses")?;
                let path = tree_path(&arg(1, "a path")?);
                let full = self.full_path(&id, &path);
                self.copy_out = Some(full.display().to_string());
                Ok(())
            }
            Command::NewTerminalIn => {
                let id = self.owned_machine(&arg(0, "a machine")?, "browses")?;
                let path = tree_path(&arg(1, "a folder")?);
                let full = self.full_path(&id, &path);
                if full.is_relative() {
                    return Err("where that folder is isn't known yet: its machine's folders aren't listed".into());
                }
                self.new_terminal_in(&id, &full)
            }
            Command::Pin => {
                let id = self.owned_machine(&arg(0, "a machine")?, "pins")?;
                self.pin(&id, &tree_path(&arg(1, "a folder")?))
            }
            Command::Unpin => {
                let id = self.owned_machine(&arg(0, "a machine")?, "pins")?;
                let pin = self.pin_named(&id, &arg(1, "a pin's folder")?)?.id;
                self.edit_pins(&id, PinEdit::Unpin(PinItem::Pin(pin)))
            }
            Command::OpenPin => {
                let id = self.owned_machine(&arg(0, "a machine")?, "pins")?;
                let pin = self.pin_named(&id, &arg(1, "a pin's folder")?)?;
                self.open_pin(&id, pin.id)
            }
            Command::GroupPin => {
                let id = self.owned_machine(&arg(0, "a machine")?, "pins")?;
                let pin = self.pin_named(&id, &arg(1, "the pin dragged")?)?.id;
                let onto = self.pin_named(&id, &arg(2, "the pin it's dropped on")?)?.id;
                self.drop_pin(&id, pin, PinItem::Pin(onto))
            }
            Command::UngroupPin => {
                let id = self.owned_machine(&arg(0, "a machine")?, "pins")?;
                let pin = self.pin_named(&id, &arg(1, "a pin's folder")?)?.id;
                self.ungroup(&id, pin)
            }
            Command::RenameGroup => {
                let id = self.owned_machine(&arg(0, "a machine")?, "pins")?;
                let pin = self.pin_named(&id, &arg(1, "a pin's folder in the group")?)?.id;
                let name = args.get(2..).map(|a| a.join(" ")).filter(|n| !n.is_empty());
                let Some(name) = name else { return Err("`pin.rename-group` needs the group's new name".into()) };
                let shown = self.shown_pins(&id);
                let Some(group) = f::group_of(&shown, pin).map(|g| g.id) else {
                    return Err("that pin isn't in a group".into());
                };
                self.rename_group(&id, group, &name)
            }
            Command::ViewerFind => {
                let (pane, _) = self.shown_viewer().ok_or("no file is shown")?;
                let query = args.join(" ");
                if let Some(v) = self.viewers.get_mut(&pane) {
                    v.search(&query);
                }
                Ok(())
            }
            Command::ViewerFindNext => {
                let (pane, _) = self.shown_viewer().ok_or("no file is shown")?;
                if let Some(v) = self.viewers.get_mut(&pane) {
                    v.next_match(if args.first().map(String::as_str) == Some("previous") { -1 } else { 1 });
                }
                Ok(())
            }
            Command::ViewerReload => {
                let (pane, v) = self.shown_viewer().ok_or("no file is shown")?;
                // Its machine was forgotten: nothing is read there.
                if let Some(why) = self.removed(&v.machine) {
                    return Err(why);
                }
                self.read_viewer(pane);
                Ok(())
            }
            _ => Err(format!("`{}` isn't a files command", command.id())),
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
        let ask = self.files.list(&machine, "");
        self.ask(ask);
    }

    // ---- the tree ----

    /// A folder's listing came, or why not; the next waiting one is asked for.
    pub fn on_listed(&mut self, machine: &MachineId, path: &str, result: Result<Listing, String>) {
        // A late answer from a machine no longer listed (forgotten): its tree
        // is gone, and isn't made again.
        if self.machines.get(machine).is_none() {
            return;
        }
        // One a worktrees tab's tree asked for is its own.
        let Some(result) = self.on_worktree_listed(machine, path, result) else { return };
        let next = self.files.listed(machine, path, result);
        self.ask(next);
    }

    /// The window gained focus, or "Refresh": every expanded folder on
    /// screen (or all of them, `all`) is read again, never on a timer.
    pub(super) fn read_folders_again(&mut self, on_screen: bool) {
        let shown: Vec<MachineId> = self.machines.owned().map(|m| m.id.clone()).collect();
        let visible = on_screen.then(|| self.folders_on_screen());
        for id in shown {
            if !self.folders_shown(&id) || self.refused_on(&id).is_some() {
                continue;
            }
            if !self.files.trees.get(&id).is_some_and(|t| t.open) {
                self.sync_tree(&id);
                continue;
            }
            let only = visible.as_ref().map(|v| v.get(&id).cloned().unwrap_or_default());
            for path in self.files.to_read_again(&id, only.as_ref()) {
                let ask = self.files.list(&id, &path);
                self.ask(ask);
            }
            self.check_pins(&id);
        }
    }

    /// The folders whose rows are on screen now, by machine.
    fn folders_on_screen(&self) -> BTreeMap<MachineId, BTreeSet<String>> {
        let (rows, _) = super::super::sidebar::rows(self);
        let view = super::super::sidebar::split(self, self.win().window.1).machines;
        let (top, bottom) = (self.win().sidebar_scroll, self.win().sidebar_scroll + view);
        let mut out: BTreeMap<MachineId, BTreeSet<String>> = BTreeMap::new();
        for p in rows.iter().filter(|p| p.y + p.h > top && p.y < bottom) {
            match &p.row {
                super::super::sidebar::Row::Entry { machine, path, folder: true, expanded: true, .. } => {
                    let parent = Path::new(path).parent().map(|p| p.display().to_string()).unwrap_or_default();
                    let on = out.entry(machine.clone()).or_default();
                    on.insert(path.clone());
                    on.insert(parent);
                }
                super::super::sidebar::Row::Entry { machine, path, .. } => {
                    // A file or a closed folder: its parent is on screen.
                    let parent = Path::new(path).parent().map(|p| p.display().to_string()).unwrap_or_default();
                    out.entry(machine.clone()).or_default().insert(parent);
                }
                _ => {}
            }
        }
        out
    }

    /// Whether each of `machine`'s pins drawn still exists: its folder
    /// listed (bounded as every listing is); one that isn't there says
    /// "missing".
    fn check_pins(&mut self, machine: &MachineId) {
        if self.refused_on(machine).is_some() {
            return;
        }
        let folders: Vec<PathBuf> =
            f::all_pins(&self.shown_pins(machine)).iter().map(|(p, _)| p.folder.clone()).take(f::QUEUED).collect();
        for folder in folders {
            let Some(path) = folder.to_str().map(str::to_string) else { continue };
            let ask = self.files.list(machine, &path);
            self.ask(ask);
        }
    }
}

#[cfg(test)]
mod tests;
