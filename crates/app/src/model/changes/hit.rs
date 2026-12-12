//! What can be clicked in a changes view.

use super::{DiffLayout, List};
use yori_client::git::Compare;

/// Something in a changes view that can be clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// The branch button: opens the branch switcher.
    Branch,
    /// Uncommitted or Branch vs main.
    Compare(Compare),
    /// A file's row: shows it.
    File(List, String),
    /// A file's checkbox: stages it (not staged) or unstages it (staged).
    Check(List, String),
    /// The commit message field.
    Message,
    /// The commit button.
    Commit,
    /// Unified or Side by side.
    Layout(DiffLayout),
    /// Stage file (or Unstage file, in the staged list).
    StageFile,
    /// Stage hunk (or Unstage hunk) on hunk `n` (from 0).
    StageHunk(usize),
    /// Stage all, at the right of Not staged's heading.
    StageAll,
    /// Unstage all, at the right of Staged's heading.
    UnstageAll,
    /// A hovered Not staged row's Discard changes, Delete file or Restore
    /// file, by its file's path.
    Discard(String),
    /// Discard hunk on hunk `n` (from 0) of a Not staged file.
    DiscardHunk(usize),
    /// Hunk `n` (from 0) itself: hovered, it shows its Discard hunk.
    Hunk(usize),
    /// A fold: shows the unchanged lines before hunk `n`.
    Fold(usize),
    /// "Show" on a big file.
    Open,
    /// The diff itself (scrolls; focuses the view).
    Diff,
    /// The file list itself.
    Files,
    /// The sync button, the "⋯" button, the field under the header and
    /// "Run in a terminal".
    Actions(crate::model::git_actions::Hit),
}
