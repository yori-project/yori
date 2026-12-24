//! Each command's id, title and group, in the order Jump anywhere lists
//! them: a row per command, so its id, its title, its group and its place
//! are said once.
//!
//! The rows make [`Command::all`], [`Command::id`], [`Command::title`] and
//! [`Command::group`]. The last three are matches over every command with
//! no catch-all: a command added to [`Command`] without a row here doesn't
//! compile.

use super::{Command, CommandGroup, Git};
use crate::model::git_commands::GitCommand;

/// [`Command::all`], [`Command::id`], [`Command::title`] and
/// [`Command::group`] from a row per command (`Variant => "id", "Title",
/// Group;`), in Jump anywhere's order: those before "Show tab 1" to "Show
/// tab 9", those after them, the changes view's and the branch switcher's
/// ([`Git`], every one the pane's, so their rows name no group), then,
/// after the git menu's ([`GitCommand`], which says its own), the last
/// ones.
macro_rules! commands {
    (
        before_tabs { $($before:ident => $before_id:literal, $before_title:literal, $before_group:ident;)* }
        after_tabs { $($after:ident => $after_id:literal, $after_title:literal, $after_group:ident;)* }
        git { $($git:ident => $git_id:literal, $git_title:literal;)* }
        last { $($last:ident => $last_id:literal, $last_title:literal, $last_group:ident;)* }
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
                if !crate::panel::SUPPORTED { all.retain(|c| !matches!(*c,Command::Extensions)); }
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

            /// The part of the app that runs it.
            pub fn group(self) -> CommandGroup {
                match self {
                    $(Command::$before => CommandGroup::$before_group,)*
                    Command::SelectTab(_) => CommandGroup::Tab,
                    $(Command::$after => CommandGroup::$after_group,)*
                    Command::Git(_) | Command::GitMenu(_) => CommandGroup::Pane,
                    $(Command::$last => CommandGroup::$last_group,)*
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
        Jump => "jump", "Jump anywhere", Window;
        NewTab => "tab.new", "New tab", Window;
        NewTabMenu => "tab.new-menu", "New tab: a terminal or an agent", Tab;
        NewSession => "session.new", "New session", Window;
        NewWindow => "window.new", "New window", Window;
        CloseWindow => "window.close", "Close window", Window;
        NextWindow => "window.next", "Next window", Window;
        PreviousWindow => "window.previous", "Previous window", Window;
        FocusWindow => "window.focus", "Go to window", Window;
        TabToNewWindow => "tab.to-new-window", "Move tab to new window", Window;
        TabToWindow => "tab.to-window", "Move tab to window", Window;
        SplitRight => "pane.split-right", "Split right", Pane;
        SplitDown => "pane.split-down", "Split down", Pane;
        NextPane => "pane.next", "Next pane", Pane;
        PreviousPane => "pane.previous", "Previous pane", Pane;
        ClosePane => "pane.close", "Close pane", Pane;
        ZoomPane => "pane.zoom", "Zoom pane", Pane;
        PaneToTab => "pane.to-tab", "Move pane to a tab of its own", Pane;
        PaneToPrivate => "pane.to-private", "Move pane to a private session", Pane;
        EndTerminal => "terminal.end", "End terminal", Pane;
        // "Don't keep terminal" in Jump anywhere when the focused one
        // is kept (`Workspace::command_title`).
        KeepTerminal => "terminal.keep", "Keep terminal", Pane;
        TakeOrHandBack => "drive.take-or-hand-back", "Drive: take, ask, or hand back", Pane;
        Ask => "drive.ask", "Ask to drive", Pane;
        HandOver => "drive.hand-over", "Hand over to the asker", Pane;
        NotNow => "drive.not-now", "Not now: turn down an ask", Pane;
        Share => "session.share", "Share session", Pane;
        SessionHistory => "session.history", "Session history", Pane;
        Chat => "chat.toggle", "Chat", Pane;
        ExpandChat => "chat.expand", "Expand chat", Pane;
        CollapseChat => "chat.collapse", "Collapse chat", Pane;
        NextTab => "tab.next", "Next tab", Tab;
        PreviousTab => "tab.previous", "Previous tab", Tab;
        NextSession => "tab.next-session", "Next session's tabs", Tab;
        PreviousSession => "tab.previous-session", "Previous session's tabs", Tab;
    }
    after_tabs {
        Copy => "edit.copy", "Copy", Typing;
        Paste => "edit.paste", "Paste", Typing;
        SelectAll => "edit.select-all", "Select all", Typing;
        EchoSelection => "echo.selection", "Echo the selection", Pane;
        LineStart => "input.line-start", "Go to the start of the line", Typing;
        LineEnd => "input.line-end", "Go to the end of the line", Typing;
        DeleteToLineStart => "input.delete-to-line-start", "Delete to the start of the line", Typing;
        SendText => "input.send", "Send text", Typing;
        PreviousPrompt => "scroll.previous-prompt", "Scroll to the previous prompt", Typing;
        NextPrompt => "scroll.next-prompt", "Scroll to the next prompt", Typing;
        ScrollPageUp => "scroll.page-up", "Scroll up a page", Typing;
        ScrollPageDown => "scroll.page-down", "Scroll down a page", Typing;
        ScrollLineUp => "scroll.line-up", "Scroll up a line", Typing;
        ScrollLineDown => "scroll.line-down", "Scroll down a line", Typing;
        ScrollTop => "scroll.top", "Scroll to the top", Typing;
        ScrollBottom => "scroll.bottom", "Scroll to the bottom", Typing;
        ToggleSidebar => "sidebar.toggle", "Collapse or open the sidebar", Tab;
        StarMachine => "machine.star", "Star a machine", Machine;
        CollapseMachine => "machine.collapse", "Collapse or expand a machine", Machine;
        SetSsh => "machine.set-ssh", "SSH address for a machine", Machine;
        RemoveMachine => "machine.remove", "Remove a machine", Machine;
        RenameMachine => "machine.rename", "Rename a machine", Machine;
        UpdateMachine => "machine.update", "Update a machine", Machine;
        UpdateAll => "machine.update-all", "Update this machine and every server", Machine;
        MatchMachine => "machine.match", "Update a machine to match this one", Machine;
        LeaveShared => "session.leave", "Leave a shared session", Machine;
        ConnectMachine => "machine.connect", "Add a machine", Connect;
        OpenPairing => "pairing.open", "Let another device add this one", Connect;
        PairNearby => "connect.pair", "Add a machine nearby", Connect;
        AnswerPairing => "connect.answer", "Answer the pairing's code", Connect;
        LookNearby => "connect.look-again", "Look again for machines nearby", Connect;
        InstallMachine => "connect.install", "Install and connect a server", Connect;
        GoOn => "connect.go-on", "Answer an install's go-ahead", Machine;
        Linger => "connect.linger", "Answer whether its terminals keep running", Machine;
        AddMachineByKey => "connect.add-key", "Add a machine by its key", Connect;
        Settings => "settings.open", "Settings", Window;
        SettingsMachines => "settings.machines", "Settings: Machines", Machine;
        AgentsView => "agents.view", "Agents view", Window;
        SwitchTheme => "theme.switch", "Switch theme", Window;
        OpenSession => "session.open", "Open session", Tab;
        StartAgent => "agent.start", "Start an agent", Tab;
        FavouriteAgent => "agent.favourite", "Favourite agent", Window;
        ToggleFolders => "machine.folders", "Show or hide a machine's folders", Folder;
        ToggleFolder => "folder.toggle", "Expand or collapse a folder", Folder;
        ToggleHidden => "folder.hidden", "Show or hide hidden files", Folder;
        RefreshFolders => "folder.refresh", "Refresh folders", Folder;
        OpenFile => "file.open", "Open file", Folder;
        CopyPath => "file.copy-path", "Copy path", Folder;
        NewTerminalIn => "folder.new-terminal", "New terminal tab in a folder", Folder;
        Pin => "pin.add", "Pin a folder", Pin;
        Unpin => "pin.remove", "Unpin", Pin;
        OpenPin => "pin.open", "New terminal tab in a pin", Pin;
        PinFiles => "pin.files", "Show or hide a pin's files", Pin;
        GroupPin => "pin.group", "Group a pin with another", Pin;
        UngroupPin => "pin.ungroup", "Take a pin out of its group", Pin;
        RenameGroup => "pin.rename-group", "Rename a group", Pin;
        ViewerFind => "viewer.find", "Find in file", Viewer;
        ViewerFindNext => "viewer.find-next", "Find next", Viewer;
        ViewerReload => "viewer.reload", "Reload file", Viewer;
        ViewerSave => "viewer.save", "Save file", Viewer;
        ViewerOverwrite => "viewer.overwrite", "Overwrite file on disk", Viewer;
        TerminalFind => "terminal.find", "Find in terminal", Pane;
        TerminalFindNext => "terminal.find-next", "Find next in terminal", Pane;
        TerminalFindPrevious => "terminal.find-previous", "Find previous in terminal", Pane;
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
        OpenWorktrees => "worktrees.open", "Show worktrees", Pane;
        CleanUpWorktree => "worktrees.clean-up", "Clean up worktree", Pane;
        ForwardOpen => "forward.open", "Forward a port of a machine", Machine;
        ForwardStop => "forward.stop", "Stop forwarding a port", Machine;
        RunSnippet => "snippet.run", "Run a snippet", Typing;
        CreateSnippet => "snippet.create", "Create snippet", Typing;
        RunQuickAction => "quick_action.run", "Run a quick action", Window;
        AddQuickActionIcon => "quick_action.add-icon", "Add quick action icon", Window;
        QuickStart => "quick-start.open", "Quick start", Window;
        Extensions => "extensions.open", "Extensions", Window;
    }
}
