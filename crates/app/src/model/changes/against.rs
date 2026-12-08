//! What a read of a repository's changes compared against, in one value:
//! which comparison was asked for, what the repository had to compare
//! with, and what a working tree was compared with in its place.

use yori_client::git::{Changes, Compare};
use yori_client::worktrees::ComparedWith;

/// What a read compared against.
pub(super) enum Against<'a> {
    /// `HEAD` and the index: what isn't committed.
    Head,
    /// A branch's merge base with this default branch.
    BranchBase(&'a str),
    /// A working tree's merge base with this default branch, as its
    /// machine's daemon found it.
    TreeBase(&'a str),
    /// A working tree its daemon compared with its own last commit.
    OwnCommit,
    /// A working tree on a branch with no commit: nothing.
    Nothing,
    /// No default branch to compare with.
    NoBase,
}

impl<'a> Against<'a> {
    /// What a read comparing `compare` that found `read` was against. A
    /// working tree's is what its daemon said, which `compare` carries;
    /// a branch's is the default branch its read found.
    pub(super) fn of(compare: &'a Compare, read: Option<&'a Changes>) -> Against<'a> {
        match compare {
            Compare::Uncommitted => Against::Head,
            Compare::Branch => read.and_then(|r| r.base.as_deref()).map_or(Against::NoBase, Against::BranchBase),
            Compare::WorkingTree(ComparedWith::MergeBase { branch, .. }) => Against::TreeBase(branch),
            Compare::WorkingTree(ComparedWith::Head) => Against::OwnCommit,
            Compare::WorkingTree(ComparedWith::Nothing) => Against::Nothing,
        }
    }

    /// What a read against this with no file to list says in place of a
    /// diff.
    pub(super) fn nothing_note(&self) -> String {
        match self {
            Against::Head => "nothing to commit: the work tree is as HEAD has it".into(),
            Against::OwnCommit => {
                "nothing uncommitted here (compared with its own last commit: there is no merge base)".into()
            }
            Against::Nothing => "nothing here yet: its branch has no commit".into(),
            Against::NoBase => "no main or master to compare with".into(),
            Against::BranchBase(base) => format!("nothing on this branch since {base}"),
            Against::TreeBase(base) => format!("nothing changed here since {base}"),
        }
    }
}
