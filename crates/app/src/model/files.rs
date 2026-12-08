//! Each machine's folders and pins in the sidebar: the folder tree, lazy from
//! the machine's home ("~ (all folders)"), each folder listed by that machine's
//! daemon when it is expanded, at most 4 listings in flight per machine and 64
//! waiting; and the machine's pins and groups, as its daemon keeps them, with
//! this app's edits drawn over them until it answers.
//!
//! What is expanded, which machines show their folders, hidden entries
//! and collapsed groups are this device's own. Only an
//! Owner of a machine browses it: machines under "Shared with you"
//! have no folders, and their daemons refuse anyway.

use super::machines::MachineId;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use yori_client::files::{Entry, EntryKind, Listing};
use yori_client::{GroupId, PinEdit, Pinned, Pins};

mod pins;

pub use pins::{all_pins, apply, find_pin, group_of, inside, pin_name};

/// The most folders expanded per machine: the oldest collapses.
pub const MAX_EXPANDED: usize = 64;
/// The most rows drawn per folder, then "N more".
pub const MAX_ROWS: usize = 500;
/// The most listings in flight per machine.
pub const IN_FLIGHT: usize = 4;
/// The most listings waiting per machine: past it the oldest waiting goes.
pub const QUEUED: usize = 64;

/// A folder's listing as the tree has it.
#[derive(Debug, Clone, PartialEq)]
pub enum Listed {
    /// Asked for, not answered yet (nothing listed before).
    Reading,
    /// Its entries, as shown: folders first, then files, each by name.
    Done(Listing),
    /// It couldn't be listed, and why.
    Failed(String),
}

/// One machine's tree.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    /// "~ (all folders)" is expanded.
    pub open: bool,
    /// Hidden entries (names starting with `.`) are shown.
    pub hidden: bool,
    /// The machine's home, as its daemon resolved it (from listing it).
    pub home: Option<PathBuf>,
    /// The folders expanded below home, by their path from it, oldest first.
    pub expanded: Vec<String>,
    /// Each folder's listing, by its path from home ("" for home).
    pub listings: HashMap<String, Listed>,
    /// Folders showing every row past [`MAX_ROWS`] ("N more" clicked).
    pub all_rows: BTreeSet<String>,
    /// Listings in flight.
    in_flight: usize,
    /// Listings waiting, by path.
    queue: VecDeque<String>,
}

impl Tree {
    /// Whether `folder` (a path from home) is drawn expanded.
    pub fn is_expanded(&self, folder: &str) -> bool {
        if folder.is_empty() { self.open } else { self.open && self.expanded.iter().any(|f| f == folder) }
    }

    /// `path`'s listing came (or failed): a listing of home says where
    /// home is; what it listed before stays after a failure, unless it's gone.
    fn take_listing(&mut self, path: &str, result: Result<Listing, String>) {
        match result {
            Ok(mut listing) => {
                if path.is_empty() {
                    self.home = Some(listing.folder.clone());
                }
                sort(&mut listing.entries);
                self.listings.insert(path.to_string(), Listed::Done(listing));
            }
            Err(why) => {
                // What it listed before stays, unless it's gone.
                let gone = is_missing(&why);
                if gone || !matches!(self.listings.get(path), Some(Listed::Done(_))) {
                    self.listings.insert(path.to_string(), Listed::Failed(why));
                }
                if gone && !path.is_empty() {
                    self.expanded.retain(|f| f != path && !f.starts_with(&format!("{path}/")));
                }
            }
        }
    }

    /// The folders listed whose path crosses a symlink: each as reached
    /// (under home, or as asked) and as its daemon resolved it, for
    /// [`resolve`].
    pub fn aliases(&self) -> Vec<(PathBuf, PathBuf)> {
        let Some(home) = &self.home else { return Vec::new() };
        self.listings
            .iter()
            .filter_map(|(path, listed)| {
                let Listed::Done(listing) = listed else { return None };
                let reached = if path.is_empty() { home.clone() } else { home.join(path) };
                (reached != listing.folder).then(|| (reached, listing.folder.clone()))
            })
            .collect()
    }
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
    /// Each machine's tree.
    pub trees: BTreeMap<MachineId, Tree>,
    /// Machines whose folder tree is shown (hidden by default, this
    /// machine too): this device's own,
    /// from the folders button (`Workspace::folders_shown`).
    pub toggled: BTreeSet<MachineId>,
    /// Groups collapsed in the sidebar (clicking a group).
    pub collapsed: BTreeSet<(MachineId, GroupId)>,
    /// Pinned folders known not to exist now: their rows say "missing".
    pub missing: BTreeSet<(MachineId, PathBuf)>,
    /// This app's pin edits not answered yet, in order.
    pub pending: Vec<PendingPins>,
    /// The last pin edit's number.
    pub next_op: u64,
    /// Machines whose `~` was listed only to learn their home, since they
    /// were last reached: asked once a connection, again only after it is
    /// reached again.
    pub homes_asked: BTreeSet<MachineId>,
}

/// A listing the bridge should ask a machine for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The machine.
    pub machine: MachineId,
    /// The folder: a path from home ("" for home), or absolute (a pin's).
    pub path: String,
}

impl Files {
    /// The tree of `machine`, made the first time.
    pub fn tree(&mut self, machine: &MachineId) -> &mut Tree {
        self.trees.entry(machine.clone()).or_default()
    }

    /// How many listings have been asked for and aren't back yet, or wait
    /// their turn behind those.
    pub fn pending(&self) -> usize {
        self.trees.values().map(|t| t.in_flight + t.queue.len()).sum()
    }

    /// Ask for `path`'s listing on `machine`, within the bounds: at once
    /// while fewer than [`IN_FLIGHT`] are, else waiting (once; the oldest
    /// waiting going past [`QUEUED`]). What to ask now, if anything.
    pub fn list(&mut self, machine: &MachineId, path: &str) -> Option<Ask> {
        let tree = self.tree(machine);
        if !tree.listings.contains_key(path) {
            tree.listings.insert(path.to_string(), Listed::Reading);
        }
        if tree.in_flight < IN_FLIGHT {
            tree.in_flight += 1;
            return Some(Ask { machine: machine.clone(), path: path.to_string() });
        }
        if !tree.queue.iter().any(|p| p == path) {
            if tree.queue.len() >= QUEUED
                && let Some(gone) = tree.queue.pop_front()
                && tree.listings.get(&gone) == Some(&Listed::Reading)
            {
                tree.listings.remove(&gone);
            }
            tree.queue.push_back(path.to_string());
        }
        None
    }

    /// `path`'s listing on `machine` came (or failed): taken in, and the
    /// next waiting one to ask for, if any. A listing of home says where
    /// home is; one of a pin's folder says whether it is missing.
    pub fn listed(&mut self, machine: &MachineId, path: &str, result: Result<Listing, String>) -> Option<Ask> {
        let absolute = Path::new(path).is_absolute();
        if absolute {
            self.note_missing(machine, path, &result);
        }
        let tree = self.tree(machine);
        tree.in_flight = tree.in_flight.saturating_sub(1);
        if !absolute || tree.listings.contains_key(path) {
            tree.take_listing(path, result);
        }
        let next = tree.queue.pop_front()?;
        tree.in_flight += 1;
        Some(Ask { machine: machine.clone(), path: next })
    }

    /// Note whether a pin's folder, `path` on `machine`, is missing, as its
    /// listing says.
    fn note_missing(&mut self, machine: &MachineId, path: &str, result: &Result<Listing, String>) {
        let key = (machine.clone(), PathBuf::from(path));
        match result {
            Ok(_) => {
                self.missing.remove(&key);
            }
            Err(why) if is_missing(why) => {
                self.missing.insert(key);
            }
            Err(_) => {}
        }
    }

    /// Every listing in flight or waiting for `machine` failed at once (its
    /// client went): nothing more is waited for.
    pub fn forget_machine(&mut self, machine: &MachineId) {
        self.trees.remove(machine);
        self.pending.retain(|p| &p.machine != machine);
        self.missing.retain(|(m, _)| m != machine);
        self.collapsed.retain(|(m, _)| m != machine);
        self.homes_asked.remove(machine);
    }

    /// Expand or collapse `folder` (a path from home; "" is "~ (all
    /// folders)") of `machine`: expanding lists it (read again each time); the
    /// 65th expanded collapses the oldest. What to ask for.
    pub fn toggle(&mut self, machine: &MachineId, folder: &str) -> Option<Ask> {
        let tree = self.tree(machine);
        if folder.is_empty() {
            tree.open = !tree.open;
            if !tree.open {
                return None;
            }
        } else if let Some(i) = tree.expanded.iter().position(|f| f == folder) {
            tree.expanded.remove(i);
            // Its sub-folders collapse with it.
            tree.expanded.retain(|f| !f.starts_with(&format!("{folder}/")));
            return None;
        } else {
            tree.expanded.push(folder.to_string());
            if tree.expanded.len() > MAX_EXPANDED {
                tree.expanded.remove(0);
            }
        }
        self.list(machine, folder)
    }

    /// The folders of `machine` to read again (the window gained focus,
    /// or "Refresh"): home and each expanded one, those of `only` if given
    /// (the ones on screen).
    pub fn to_read_again(&self, machine: &MachineId, only: Option<&BTreeSet<String>>) -> Vec<String> {
        let Some(tree) = self.trees.get(machine) else { return Vec::new() };
        if !tree.open {
            return Vec::new();
        }
        std::iter::once(String::new())
            .chain(tree.expanded.iter().cloned())
            .filter(|f| only.is_none_or(|o| o.contains(f)))
            .collect()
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

/// Whether a daemon's refusal says the path isn't there.
pub fn is_missing(why: &str) -> bool {
    let w = why.to_ascii_lowercase();
    w.contains("no such file") || w.contains("not found") || w.contains("doesn't exist") || w.contains("isn't there")
}

/// Folders first, then files and the rest, each by name.
pub fn sort(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        let rank = |e: &Entry| if e.kind == EntryKind::Folder { 0 } else { 1 };
        rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name))
    });
}

#[cfg(test)]
mod tests;
