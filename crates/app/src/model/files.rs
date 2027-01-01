//! Each machine's folders and pins in the sidebar: the folder tree, lazy from
//! the machine's home, and each open pin's tree from its folder, each folder
//! listed by that machine's daemon when it is shown, at most 4 listings in
//! flight per machine and 64 waiting; and the machine's pins and groups, as
//! its daemon keeps them, with this app's edits drawn over them until it
//! answers.
//!
//! What is expanded, which pins are open, which machines show their folders,
//! hidden entries and collapsed groups are this device's own, in memory. Only
//! an Owner of a machine browses it: machines under "Shared with you" have no
//! folders, and their daemons refuse anyway.

use super::layout::PaneId;
use super::machines::MachineId;
use super::settings::FolderMode;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use yori_client::files::{Entry, EntryKind, Listing};
use yori_client::{GroupId, PinEdit, PinId, Pinned, Pins};

pub mod browse;
mod moved;
mod pins;
mod tree;

pub use browse::{Breadcrumb, FolderNavHit, breadcrumbs, display_folder, normalize_default_folder};
pub use pins::{all_pins, apply, find_pin, group_of, inside, pin_name};
pub use tree::{Expansion, Listed, Purpose, Refusal, Top, Tree};

/// The most expansions per machine (an expanded folder, or an open pin):
/// the oldest goes.
pub const MAX_EXPANDED: usize = 64;
/// The most rows drawn per folder, then "N more".
pub const MAX_ROWS: usize = 500;
/// The most listings in flight per machine.
pub const IN_FLIGHT: usize = 4;
/// The most listings waiting per machine.
pub const QUEUED: usize = 64;

/// Who asked for a listing, and so takes its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asker {
    /// The sidebar's trees: a machine's folders and its open pins.
    Sidebar,
    /// The tree of the worktrees tab in this pane.
    Worktrees(PaneId),
}

/// A folder or file in one of a machine's trees, as that tree draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InTree {
    /// The machine.
    pub machine: MachineId,
    /// The open pin whose tree it is in, or none for the folder tree.
    pub pin: Option<PinId>,
    /// Its path: from home in the folder tree, absolute in a pin's.
    pub path: String,
}

/// `path` as its daemon would resolve it, as far as `aliases` (each a
/// path as reached and as resolved) tell: the longest alias it's in or
/// under replaced, else as it is. Pins are kept resolved, while a
/// terminal's folder, or a tree row, is the path as reached, so the two
/// are compared resolved.
pub fn resolve(path: &Path, aliases: &[(PathBuf, PathBuf)]) -> PathBuf {
    aliases
        .iter()
        .filter(|(reached, _)| path.starts_with(reached))
        .max_by_key(|(reached, _)| reached.components().count())
        .and_then(|(reached, resolved)| {
            let rest = path.strip_prefix(reached).ok()?;
            Some(if rest.as_os_str().is_empty() { resolved.clone() } else { resolved.join(rest) })
        })
        .unwrap_or_else(|| path.to_path_buf())
}

/// An edit to a machine's pins, drawn until its daemon answers.
#[derive(Debug, Clone)]
pub struct PendingPins {
    /// Which edit, for its answer.
    pub op: u64,
    /// The machine.
    pub machine: MachineId,
    /// The edit.
    pub edit: PinEdit,
}

/// Every machine's folders and pins, as the sidebar draws them.
#[derive(Debug, Clone, Default)]
pub struct Files {
    /// Trees are shared across windows, including those with a dedicated files list.
    pub list_visible: bool,
    /// Each machine's tree.
    pub trees: BTreeMap<MachineId, Tree>,
    /// Machines whose folder tree is shown (hidden by default, this
    /// machine too): this device's own,
    /// from the folders button (`Workspace::folders_shown`).
    pub toggled: BTreeSet<MachineId>,
    /// Groups collapsed in the sidebar (clicking a group).
    pub collapsed: BTreeSet<(MachineId, GroupId)>,
    /// Pinned folders whose daemon said they aren't there: their rows say
    /// "missing".
    pub missing: BTreeSet<(MachineId, PathBuf)>,
    /// This app's pin edits not answered yet, in order.
    pub pending: Vec<PendingPins>,
    /// The last pin edit's number.
    pub next_op: u64,
    /// The last create, rename or move's number.
    pub last_file_op: u64,
    /// Machines whose `~` was listed only to learn their home, since they
    /// were last reached: asked once a connection, again only after it is
    /// reached again.
    pub homes_asked: BTreeSet<MachineId>,
    /// Machines whose daemon advertises the `"file-ops"` capability.
    pub file_ops_machines: BTreeSet<MachineId>,
    /// Per-machine default starting folder for the sidebar (`""` / absent is `~`).
    pub default_homes: BTreeMap<MachineId, String>,
    /// How folders open in the sidebar (`Tree` or `Browse`).
    pub folder_mode: FolderMode,
}

/// A listing the bridge should ask a machine for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The machine.
    pub machine: MachineId,
    /// The folder's key: a path from home ("" for home), or absolute.
    pub path: String,
}

impl Files {
    /// The tree of `machine`, made the first time.
    pub fn tree(&mut self, machine: &MachineId) -> &mut Tree {
        self.trees.entry(machine.clone()).or_default()
    }

    /// A number for a create, rename or move, no other's in this app.
    pub fn new_file_op(&mut self) -> u64 {
        self.last_file_op += 1;
        self.last_file_op
    }

    /// How many listings have been asked for and aren't back yet, or wait
    /// their turn behind those.
    pub fn pending(&self) -> usize {
        self.trees.values().map(|t| t.in_flight + t.queue.len()).sum()
    }

    /// Ask for the listing of the folder at `path` (from home, or
    /// absolute) on `machine`, for `purpose`, within the bounds
    /// ([`Tree::ask`]). What to ask now, if anything.
    pub fn list(&mut self, machine: &MachineId, path: &str, purpose: Purpose) -> Option<Ask> {
        let tree = self.tree(machine);
        let key = tree.key(path);
        tree.ask(&key, purpose).then(|| Ask { machine: machine.clone(), path: key })
    }

    /// The listing of `path` on `machine` came, or why not: taken in under
    /// its key, as the rule is now (home and under it always: home's
    /// answer says where home is; outside home only if still asked for);
    /// and the next waiting one to ask for, if any.
    pub fn listed(&mut self, machine: &MachineId, path: &str, result: Result<Listing, Refusal>) -> Option<Ask> {
        let tree = self.tree(machine);
        let key = tree.key(path);
        if Path::new(&key).is_relative() || tree.listings.contains_key(&key) {
            tree.take_listing(&key, result);
        }
        tree.answered().map(|path| Ask { machine: machine.clone(), path })
    }

    /// Every listing in flight or waiting for `machine` failed at once (its
    /// client went): nothing more is waited for.
    pub fn forget_machine(&mut self, machine: &MachineId) {
        self.trees.remove(machine);
        self.pending.retain(|p| &p.machine != machine);
        self.missing.retain(|(m, _)| m != machine);
        self.collapsed.retain(|(m, _)| m != machine);
        self.homes_asked.remove(machine);
        self.default_homes.remove(machine);
    }

    /// Expand or collapse `folder` of `machine`'s tree from `top`, as that
    /// tree draws it (from home, or absolute in a pin's; "" is home itself,
    /// the whole tree): expanding lists it (read again each time); past
    /// [`MAX_EXPANDED`] the oldest expansion goes. What to ask for.
    pub fn toggle(&mut self, machine: &MachineId, top: Top, folder: &str) -> Option<Ask> {
        let tree = self.tree(machine);
        if top == Top::Home && folder.is_empty() {
            tree.open = !tree.open;
            if !tree.open {
                return None;
            }
        } else if tree.has_folder(top, folder) {
            tree.collapse(top, folder);
            return None;
        } else {
            tree.expand(Expansion::Folder { top, path: folder.to_string() });
        }
        self.list(machine, folder, Purpose::Drawn)
    }

    /// Open or close `machine`'s pin `pin`, whose folder is `folder`
    /// (absolute): opening lists the folder (read again each time), and
    /// counts as one expansion; closing forgets what its tree expanded.
    /// What to ask for.
    pub fn toggle_pin(&mut self, machine: &MachineId, pin: PinId, folder: &Path) -> Option<Ask> {
        let tree = self.tree(machine);
        if tree.is_open(pin) {
            tree.close_pin(pin);
            return None;
        }
        let folder = folder.display().to_string();
        tree.expand(Expansion::Pin { pin, folder: folder.clone() });
        self.list(machine, &folder, Purpose::Drawn)
    }

    /// The folders of `machine` to read again (the window gained focus,
    /// "Refresh", the machine answering again), by key: the active root
    /// folder and each folder expanded under it while its tree is shown (or
    /// only the active root in Browse mode), and each open pin's active
    /// folder and expanded folders; those of `only` if given (the ones on
    /// screen).
    pub fn to_read_again(&self, machine: &MachineId, root: &str, only: Option<&BTreeSet<String>>) -> Vec<String> {
        let Some(tree) = self.trees.get(machine) else { return Vec::new() };
        let browse = self.folder_mode == FolderMode::Browse;
        let top_root = tree.open.then(|| tree.key(root));
        let shown = tree.expanded.iter().filter_map(|e| expansion_key(tree, e, browse));
        let mut keys: Vec<String> = Vec::new();
        for key in top_root.into_iter().chain(shown) {
            if !keys.contains(&key) && only.is_none_or(|o| o.contains(&key)) {
                keys.push(key);
            }
        }
        keys
    }

    // ---- pins ----

    /// `machine`'s pins as drawn: its daemon's, with this app's edits not
    /// answered yet applied over them in order (an edit shows at once).
    /// A new pin's folder from home is drawn under `home`, where known.
    pub fn shown_pins(&self, machine: &MachineId, kept: Option<&Pins>, home: Option<&Path>) -> Vec<Pinned> {
        let mut pinned = kept.map(|p| p.pinned.clone()).unwrap_or_default();
        for p in self.pending.iter().filter(|p| &p.machine == machine) {
            apply(&mut pinned, &p.edit, home);
        }
        pinned
    }

    /// An edit to `machine`'s pins, drawn at once: its number, for the answer.
    pub fn push_edit(&mut self, machine: &MachineId, edit: PinEdit) -> u64 {
        self.next_op += 1;
        let op = self.next_op;
        self.pending.push(PendingPins { op, machine: machine.clone(), edit });
        op
    }

    /// Edit `op` was answered: no longer drawn over the daemon's pins
    /// (which have it, if it was done). Refused: why, with the machine.
    pub fn answered(&mut self, op: u64) -> Option<MachineId> {
        let i = self.pending.iter().position(|p| p.op == op)?;
        Some(self.pending.remove(i).machine)
    }
}

/// Folders first, then files and the rest, each by name.
pub fn sort(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        let rank = |e: &Entry| if e.kind == EntryKind::Folder { 0 } else { 1 };
        rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name))
    });
}

fn expansion_key(tree: &Tree, expansion: &Expansion, browse: bool) -> Option<String> {
    match expansion {
        Expansion::Pin { pin, folder } => {
            let path = if browse { tree.pin_browsing.get(pin).map(String::as_str).unwrap_or(folder) } else { folder };
            Some(tree.key(path))
        }
        Expansion::Folder { top: Top::Home, path } if tree.open && !browse => Some(tree.key(path)),
        Expansion::Folder { top: Top::Pin(_), path } if !browse => Some(tree.key(path)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
