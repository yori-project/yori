//! The git menu's commands, all in Jump anywhere. Each
//! acts on the changes view focused; from a terminal's pane a `git.*` one
//! opens that repository's changes view and runs there, so its outcome
//! and "Run in a terminal" have a place.

use crate::language::Said;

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

/// Each command's id, in the enum's order.
const IDS: [&str; 16] = [
    "git.pull",
    "git.push",
    "git.publish",
    "git.fetch",
    "git.sync",
    "git.stash",
    "git.stash-all",
    "git.stash-apply",
    "git.stash-pop",
    "git.stash-drop",
    "git.rename-branch",
    "git.delete-branch",
    "git.merge",
    "changes.amend",
    "changes.undo-commit",
    "changes.menu",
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
        IDS[self as usize]
    }

    /// What Jump anywhere calls it.
    pub fn title(self) -> Said {
        use crate::language::messages::commands;
        let title = match self {
            GitCommand::Pull => commands::git_pull(),
            GitCommand::Push => commands::git_push(),
            GitCommand::Publish => commands::git_publish(),
            GitCommand::Fetch => commands::git_fetch(),
            GitCommand::Sync => commands::git_sync(),
            GitCommand::Stash => commands::git_stash(),
            GitCommand::StashAll => commands::git_stash_all(),
            GitCommand::StashApply => commands::git_stash_apply(),
            GitCommand::StashPop => commands::git_stash_pop(),
            GitCommand::StashDrop => commands::git_stash_drop(),
            GitCommand::RenameBranch => commands::git_rename_branch(),
            GitCommand::DeleteBranch => commands::git_delete_branch(),
            GitCommand::Merge => commands::git_merge(),
            GitCommand::Amend => commands::git_amend(),
            GitCommand::UndoCommit => commands::git_undo_commit(),
            GitCommand::Menu => commands::git_menu(),
        };
        title.into()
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
        assert_eq!((GitCommand::Pull.id(), GitCommand::Pull.title().in_english().as_str()), ("git.pull", "Git: pull"));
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
