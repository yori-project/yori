//! The changes view's and the branch switcher's commands.

/// The changes view and the branch switcher's commands.
/// Each acts on the changes view focused, else the one opened last; the
/// switcher's on the focused pane's repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Git {
    /// Open the changes view of the focused pane's repository, or go to it.
    OpenChanges,
    /// Stage a hunk: `<path> <n>` (from 1), or the hunk the keys are on.
    StageHunk,
    /// Unstage a hunk of the staged list: `<path> <n>`, or the one the keys are on.
    UnstageHunk,
    /// Stage a file: `<path>`, or the file shown.
    StageFile,
    /// Unstage a file: `<path>`, or the file shown.
    UnstageFile,
    /// Stage every file Not staged lists, as last read.
    StageAll,
    /// Unstage every file Staged lists, as last read.
    UnstageAll,
    /// Discard a Not staged file's changes, asked first: `<path>`, or the file shown.
    DiscardFile,
    /// Discard a Not staged hunk, asked first: `<path> <n>` (from 1), or the hunk the keys are on.
    DiscardHunk,
    /// Commit what is staged: with `<message>`, or the message typed.
    Commit,
    /// Show the next file.
    NextFile,
    /// Show the previous file.
    PreviousFile,
    /// Move to the next hunk.
    NextHunk,
    /// Move to the previous hunk.
    PreviousHunk,
    /// Unified or side by side.
    ToggleLayout,
    /// Uncommitted or Branch vs main.
    ToggleCompare,
    /// Switch branch: `<branch>`, or open the switcher.
    SwitchBranch,
    /// Create a branch from `HEAD` and switch to it: `<branch>`.
    CreateBranch,
}
