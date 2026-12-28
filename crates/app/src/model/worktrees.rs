//! A machine's worktrees tab: every linked git
//! worktree on a machine this home owns, each a card under its
//! repository with its size on disk, the selected one's files and diffs,
//! and Clean up. One tab per machine ("studio ·
//! worktrees"), this device's own: never in a structure nor in
//! `window-state.json`, as the changes view.
//!
//! The list is the daemon's (`Client::worktrees`): the app runs no git to
//! list worktrees and works none of their facts out (D27). Only the
//! selected worktree's tree and diffs are read as the changes view reads. The
//! model runs nothing: what to ask goes out as a [`WorktreesEffect`], one ask
//! of a machine at a time and never on a timer, and what came back comes in as
//! a [`WorktreesNotice`].

pub mod batch;
mod candidate;
pub mod clean_up;
pub mod detail;
pub mod listing;
pub mod rows;
pub mod state;
pub mod tree;
pub mod view;

use super::layout::PaneId;
use super::machines::MachineId;
use crate::language::Said;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use yori_client::worktrees::{Removal, Removed, Worktrees};

/// Something the worktrees tab asks of a machine's client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreesEffect {
    /// List the machine's worktrees.
    List {
        /// The machine.
        machine: MachineId,
    },
    /// Remove the linked worktree at `path` there.
    Remove {
        /// The machine.
        machine: MachineId,
        /// The tab whose dialog asked.
        pane: PaneId,
        /// The worktree's folder, as the list gave it.
        path: PathBuf,
        /// Forced or not, and whether its branch goes too.
        removal: Removal,
    },
}

impl WorktreesEffect {
    /// What to tell the tab when its machine couldn't be asked this, and
    /// `why`.
    pub fn unanswered(self, why: Said) -> WorktreesNotice {
        match self {
            WorktreesEffect::List { machine } => WorktreesNotice::Listed { machine, result: Err(why) },
            WorktreesEffect::Remove { machine, pane, path, .. } => {
                WorktreesNotice::Removed { machine, pane, path, result: Err(NotRemoved::Unanswered(why)) }
            }
        }
    }
}

/// Why a removal didn't happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotRemoved {
    /// The machine answered no, in its words: git's own reason when git
    /// refuses.
    Refused(Said),
    /// The machine wasn't asked, or its answer never came, and why.
    Unanswered(Said),
}

/// What came back for the worktrees tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreesNotice {
    /// A machine's worktrees, or why they couldn't be listed.
    Listed {
        /// The machine.
        machine: MachineId,
        /// What its daemon said.
        result: Result<Worktrees, Said>,
    },
    /// A machine's list come once more, sent by its daemon by itself
    /// once it had measured the sizes its answer lacked: no ask is
    /// answered by it.
    Measured {
        /// The machine.
        machine: MachineId,
        /// The list, with those sizes.
        list: Worktrees,
    },
    /// A removal's answer.
    Removed {
        /// The machine.
        machine: MachineId,
        /// The tab whose dialog asked.
        pane: PaneId,
        /// The worktree's folder.
        path: PathBuf,
        /// What became of its branch, or why nothing was removed.
        result: Result<Removed, NotRemoved>,
    },
}

/// Something in a worktrees tab that can be clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// Multiple worktree selection and cleanup.
    Batch(batch::Action),
    /// The list itself (scrolls; focuses the tab).
    List,
    /// A worktree's card: selects it and shows its files.
    Row(PathBuf),
    /// A card's branch, cut short: its tooltip says it whole, and a click
    /// is the card's.
    Branch(PathBuf),
    /// When a card's worktree was made: its tooltip says the exact time, and
    /// a click is the card's.
    Made(PathBuf),
    /// When a card's last commit was, as [`Hit::Made`].
    LastCommit(PathBuf),
    /// A repository's path, cut short: its tooltip says it whole.
    Repository(PathBuf),
    /// A card's Clean up button.
    CleanUp(PathBuf),
    /// The file tree itself.
    Tree,
    /// A folder (opens or closes it) or a file (shows it) of the tree, by
    /// its path from the worktree.
    Entry {
        /// The path.
        path: String,
        /// It is a folder.
        folder: bool,
    },
    /// "N more" under a folder of the tree (its path from the worktree):
    /// shows all its rows.
    More(String),
    /// A file's text (scrolls).
    Text,
    /// Something of the diff shown: its layout, a fold, the diff itself
    /// (scrolls). Nothing of it stages.
    Diff(crate::model::changes::Hit),
    /// The dialog's Remove, or Remove anyway.
    Remove,
    /// The dialog's Cancel, or a click outside it.
    Cancel,
    /// The dialog's "Also delete branch … if merged".
    DeleteBranch,
    /// The dialog's card itself.
    Dialog,
}

/// Every machine's worktrees as last listed, and the tabs open.
#[derive(Debug, Clone, Default)]
pub struct Tabs {
    /// Each machine's list: what its tab and the icon on its sidebar row
    /// both show.
    pub listings: BTreeMap<MachineId, listing::Listing>,
    /// The tabs, by pane.
    pub views: BTreeMap<PaneId, view::View>,
    /// The machines whose sidebar row has asked since they were last
    /// reached: such a row asks once, for its icon, then on focus.
    pub rows_asked: BTreeSet<MachineId>,
}
