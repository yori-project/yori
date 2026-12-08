//! The git menu's commands, all in Jump anywhere. Each
//! acts on the changes view focused; from a terminal's pane a `git.*` one
//! opens that repository's changes view and runs there, so its outcome
//! and "Run in a terminal" have a place.

/// One command of the git menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GitCommand {
    /// `git pull --ff-only`.
    Pull,
    /// `git push`.
    Push,
    /// Publish the branch: `git push -u`.
    Publish,
    /// `git fetch`.
    Fetch,
    /// What the sync button does: pull, then push, or fetch.
    Sync,
    /// Stash the changes of tracked files: `[message]`.
    Stash,
    /// Stash new files too: `[message]`.
    StashAll,
    /// Apply a stash: `[n]`, else the latest.
    StashApply,
    /// Pop a stash: `[n]`, else the latest.
    StashPop,
    /// Drop a stash, asked first: `[n]`, else picked.
    StashDrop,
    /// Rename the branch checked out: `<name>`.
    RenameBranch,
    /// Delete a local branch: `[branch]`, else picked.
    DeleteBranch,
    /// Merge a branch into the one checked out: `[branch]`, else picked.
    Merge,
    /// Amend the last commit with what is staged.
    Amend,
    /// Undo the last commit, its changes kept staged.
    UndoCommit,
    /// Open the git menu.
    Menu,
}

/// Each command's id and what Jump anywhere calls it, in the enum's order.
const NAMES: [(&str, &str); 16] = [
    ("git.pull", "Git: pull"),
    ("git.push", "Git: push"),
    ("git.publish", "Git: publish branch"),
    ("git.fetch", "Git: fetch"),
    ("git.sync", "Git: sync (pull, then push)"),
    ("git.stash", "Git: stash"),
    ("git.stash-all", "Git: stash including new files"),
    ("git.stash-apply", "Git: apply stash"),
    ("git.stash-pop", "Git: pop stash"),
    ("git.stash-drop", "Git: drop stash"),
    ("git.rename-branch", "Git: rename branch"),
    ("git.delete-branch", "Git: delete branch"),
    ("git.merge", "Git: merge into current branch"),
    ("changes.amend", "Amend last commit"),
    ("changes.undo-commit", "Undo last commit"),
    ("changes.menu", "Git menu"),
];

impl GitCommand {
    /// Every one, in the enum's order.
    pub const ALL: [GitCommand; 16] = [
        GitCommand::Pull,
        GitCommand::Push,
        GitCommand::Publish,
        GitCommand::Fetch,
        GitCommand::Sync,
        GitCommand::Stash,
        GitCommand::StashAll,
        GitCommand::StashApply,
        GitCommand::StashPop,
        GitCommand::StashDrop,
        GitCommand::RenameBranch,
        GitCommand::DeleteBranch,
        GitCommand::Merge,
        GitCommand::Amend,
        GitCommand::UndoCommit,
        GitCommand::Menu,
    ];

    /// Its id, which never changes once shipped.
    pub fn id(self) -> &'static str {
        NAMES[self as usize].0
    }

    /// What Jump anywhere calls it.
    pub fn title(self) -> &'static str {
        NAMES[self as usize].1
    }

    /// Whether it needs an argument (so a key can't run it alone).
    pub fn needs_argument(self) -> bool {
        self == GitCommand::RenameBranch
    }

    /// Whether it acts only on a changes view already open (`changes.*`),
    /// never opening one from a terminal's pane.
    pub fn of_the_view(self) -> bool {
        matches!(self, GitCommand::Amend | GitCommand::UndoCommit | GitCommand::Menu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_of_the_gate_has_its_id_once() {
        // The names are found by each command's place in the enum.
        for (i, c) in GitCommand::ALL.iter().enumerate() {
            assert_eq!(*c as usize, i, "{c:?}");
        }
        assert_eq!((GitCommand::Pull.id(), GitCommand::Pull.title()), ("git.pull", "Git: pull"));
        assert_eq!(GitCommand::Sync.id(), "git.sync");
        assert_eq!(GitCommand::StashDrop.id(), "git.stash-drop");
        assert_eq!(GitCommand::Merge.id(), "git.merge");
        assert_eq!((GitCommand::UndoCommit.id(), GitCommand::Menu.id()), ("changes.undo-commit", "changes.menu"));
        let mut ids: Vec<&str> = GitCommand::ALL.iter().map(|c| c.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), GitCommand::ALL.len());
        assert!(GitCommand::RenameBranch.needs_argument() && !GitCommand::Merge.needs_argument());
        assert!(GitCommand::Menu.of_the_view() && !GitCommand::Pull.of_the_view());
    }
}
