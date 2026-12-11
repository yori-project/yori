//! Each command's id and title, in the order Jump anywhere lists them: a
//! row per command, so its id, its title and its place are said once.
//!
//! The rows make [`Command::all`], [`Command::id`] and [`Command::title`].
//! Those two are matches over every command with no catch-all: a command
//! added to [`Command`] without a row here doesn't compile.

use super::{Command, Git};
use crate::model::git_commands::GitCommand;

/// [`Command::all`], [`Command::id`] and [`Command::title`] from a row per
/// command (`Variant => "id", "Title";`), in Jump anywhere's order: those
/// before "Show tab 1" to "Show tab 9", those after them, the changes view's
/// and the branch switcher's ([`Git`]), then, after the git menu's
/// ([`GitCommand`], which says its own), the last ones.
macro_rules! commands {
    (
        before_tabs { $($before:ident => $before_id:literal, $before_title:literal;)* }
        after_tabs { $($after:ident => $after_id:literal, $after_title:literal;)* }
        git { $($git:ident => $git_id:literal, $git_title:literal;)* }
        last { $($last:ident => $last_id:literal, $last_title:literal;)* }
    ) => {
        impl Command {
            /// Every command, in the order Jump anywhere lists them.
            pub fn all() -> Vec<Command> {
                let mut all = vec![$(Command::$before),*];
                all.extend((1..=9).map(Command::SelectTab));
                all.extend([$(Command::$after),*]);
                all.extend([$(Command::Git(Git::$git)),*]);
                all.extend(GitCommand::ALL.map(Command::GitMenu));
                all.extend([$(Command::$last),*]);
                all
            }

            /// The command's id.
            pub fn id(self) -> String {
                match self {
                    $(Command::$before => $before_id.into(),)*
                    Command::SelectTab(n) => format!("tab.select-{n}"),
                    $(Command::$after => $after_id.into(),)*
                    $(Command::Git(Git::$git) => $git_id.into(),)*
                    Command::GitMenu(g) => g.id().into(),
                    $(Command::$last => $last_id.into(),)*
                }
            }

            /// What Jump anywhere shows for it.
            pub fn title(self) -> String {
                match self {
                    $(Command::$before => $before_title.into(),)*
                    Command::SelectTab(n) => format!("Show tab {n}"),
                    $(Command::$after => $after_title.into(),)*
                    $(Command::Git(Git::$git) => $git_title.into(),)*
                    Command::GitMenu(g) => g.title().into(),
                    $(Command::$last => $last_title.into(),)*
                }
            }
        }
    };
}

impl Command {
    /// The command with id `id`.
    pub fn from_id(id: &str) -> Option<Command> {
        Command::all().into_iter().find(|c| c.id() == id)
    }
}

commands! {
    before_tabs {
        Jump => "jump", "Jump anywhere";
        NewTab => "tab.new", "New tab";
        NewTabMenu => "tab.new-menu", "New tab: a terminal or an agent";
        NewSession => "session.new", "New session";
        NewWindow => "window.new", "New window";
        CloseWindow => "window.close", "Close window";
        NextWindow => "window.next", "Next window";
        PreviousWindow => "window.previous", "Previous window";
        FocusWindow => "window.focus", "Go to window";
        TabToNewWindow => "tab.to-new-window", "Move tab to new window";
        TabToWindow => "tab.to-window", "Move tab to window";
        SplitRight => "pane.split-right", "Split right";
        SplitDown => "pane.split-down", "Split down";
        NextPane => "pane.next", "Next pane";
        PreviousPane => "pane.previous", "Previous pane";
        ClosePane => "pane.close", "Close pane";
        ZoomPane => "pane.zoom", "Zoom pane";
        PaneToTab => "pane.to-tab", "Move pane to a tab of its own";
        PaneToPrivate => "pane.to-private", "Move pane to a private session";
        EndTerminal => "terminal.end", "End terminal";
        // "Don't keep terminal" in Jump anywhere when the focused one
        // is kept (`Workspace::command_title`).
        KeepTerminal => "terminal.keep", "Keep terminal";
        TakeOrHandBack => "drive.take-or-hand-back", "Drive: take, ask, or hand back";
        Ask => "drive.ask", "Ask to drive";
        HandOver => "drive.hand-over", "Hand over to the asker";
        NotNow => "drive.not-now", "Not now: turn down an ask";
        Share => "session.share", "Share session";
        SessionHistory => "session.history", "Session history";
        Chat => "chat.toggle", "Chat";
        ExpandChat => "chat.expand", "Expand chat";
        CollapseChat => "chat.collapse", "Collapse chat";
        NextTab => "tab.next", "Next tab";
        PreviousTab => "tab.previous", "Previous tab";
        NextSession => "tab.next-session", "Next session's tabs";
        PreviousSession => "tab.previous-session", "Previous session's tabs";
    }
    after_tabs {
        Copy => "edit.copy", "Copy";
        Paste => "edit.paste", "Paste";
        SelectAll => "edit.select-all", "Select all";
        EchoSelection => "echo.selection", "Echo the selection";
        LineStart => "input.line-start", "Go to the start of the line";
        LineEnd => "input.line-end", "Go to the end of the line";
        DeleteToLineStart => "input.delete-to-line-start", "Delete to the start of the line";
        SendText => "input.send", "Send text";
        PreviousPrompt => "scroll.previous-prompt", "Scroll to the previous prompt";
        NextPrompt => "scroll.next-prompt", "Scroll to the next prompt";
        ScrollPageUp => "scroll.page-up", "Scroll up a page";
        ScrollPageDown => "scroll.page-down", "Scroll down a page";
        ScrollLineUp => "scroll.line-up", "Scroll up a line";
        ScrollLineDown => "scroll.line-down", "Scroll down a line";
        ScrollTop => "scroll.top", "Scroll to the top";
        ScrollBottom => "scroll.bottom", "Scroll to the bottom";
        ToggleSidebar => "sidebar.toggle", "Collapse or open the sidebar";
        StarMachine => "machine.star", "Star a machine";
        CollapseMachine => "machine.collapse", "Collapse or expand a machine";
        SetSsh => "machine.set-ssh", "SSH address for a machine";
        RemoveMachine => "machine.remove", "Remove a machine";
        RenameMachine => "machine.rename", "Rename a machine";
        UpdateMachine => "machine.update", "Update a machine";
        UpdateAll => "machine.update-all", "Update this machine and every server";
        MatchMachine => "machine.match", "Update a machine to match this one";
        LeaveShared => "session.leave", "Leave a shared session";
        ConnectMachine => "machine.connect", "Add a machine";
        OpenPairing => "pairing.open", "Let another device add this one";
        PairNearby => "connect.pair", "Add a machine nearby";
        AnswerPairing => "connect.answer", "Answer the pairing's code";
        LookNearby => "connect.look-again", "Look again for machines nearby";
        InstallMachine => "connect.install", "Install and connect a server";
        GoOn => "connect.go-on", "Answer an install's go-ahead";
        Linger => "connect.linger", "Answer whether its terminals keep running";
        AddMachineByKey => "connect.add-key", "Add a machine by its key";
        Settings => "settings.open", "Settings";
        SettingsMachines => "settings.machines", "Settings: Machines";
        AgentsView => "agents.view", "Agents view";
        SwitchTheme => "theme.switch", "Switch theme";
        OpenSession => "session.open", "Open session";
        StartAgent => "agent.start", "Start an agent";
        FavouriteAgent => "agent.favourite", "Favourite agent";
        ToggleFolders => "machine.folders", "Show or hide a machine's folders";
        ToggleFolder => "folder.toggle", "Expand or collapse a folder";
        ToggleHidden => "folder.hidden", "Show or hide hidden files";
        RefreshFolders => "folder.refresh", "Refresh folders";
        OpenFile => "file.open", "Open file";
        CopyPath => "file.copy-path", "Copy path";
        NewTerminalIn => "folder.new-terminal", "New terminal tab in a folder";
        Pin => "pin.add", "Pin a folder";
        Unpin => "pin.remove", "Unpin";
        OpenPin => "pin.open", "New terminal tab in a pin";
        GroupPin => "pin.group", "Group a pin with another";
        UngroupPin => "pin.ungroup", "Take a pin out of its group";
        RenameGroup => "pin.rename-group", "Rename a group";
        ViewerFind => "viewer.find", "Find in file";
        ViewerFindNext => "viewer.find-next", "Find next";
        ViewerReload => "viewer.reload", "Reload file";
        TerminalFind => "terminal.find", "Find in terminal";
        TerminalFindNext => "terminal.find-next", "Find next in terminal";
        TerminalFindPrevious => "terminal.find-previous", "Find previous in terminal";
    }
    git {
        OpenChanges => "changes.open", "Show changes";
        SwitchBranch => "git.switch-branch", "Switch branch";
        CreateBranch => "git.create-branch", "Create branch";
        StageHunk => "changes.stage-hunk", "Stage hunk";
        UnstageHunk => "changes.unstage-hunk", "Unstage hunk";
        StageFile => "changes.stage-file", "Stage file";
        UnstageFile => "changes.unstage-file", "Unstage file";
        StageAll => "changes.stage-all", "Stage all";
        UnstageAll => "changes.unstage-all", "Unstage all";
        DiscardFile => "changes.discard-file", "Discard a file's changes";
        DiscardHunk => "changes.discard-hunk", "Discard hunk";
        Commit => "changes.commit", "Commit staged files";
        NextFile => "changes.next-file", "Next changed file";
        PreviousFile => "changes.previous-file", "Previous changed file";
        NextHunk => "changes.next-hunk", "Next hunk";
        PreviousHunk => "changes.previous-hunk", "Previous hunk";
        ToggleLayout => "changes.layout", "Diff unified or side by side";
        ToggleCompare => "changes.compare", "Changes uncommitted or branch vs main";
    }
    last {
        OpenWorktrees => "worktrees.open", "Show worktrees";
        CleanUpWorktree => "worktrees.clean-up", "Clean up worktree";
    }
}
