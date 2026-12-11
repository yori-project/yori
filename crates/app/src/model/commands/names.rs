//! Each command's id and title, in the order Jump anywhere lists them: a
//! row per command, so its id, its title and its place are said once.
//!
//! The rows make [`Command::all`], [`Command::id`], [`Command::title`] and
//! [`Command::family`].
//! Those two are matches over every command with no catch-all: a command
//! added to [`Command`] without a row here doesn't compile.

use super::{Command, Family, Git};
use crate::model::git_commands::GitCommand;

/// [`Command::all`], [`Command::id`], [`Command::title`] and
/// [`Command::family`] from a row per command (`Variant => "id", "Title",
/// Family;`), in Jump anywhere's order: those
/// before "Show tab 1" to "Show tab 9", those after them, the changes view's
/// and the branch switcher's ([`Git`]), then, after the git menu's
/// ([`GitCommand`], which says its own), the last ones.
macro_rules! commands {
    (
        before_tabs { $($before:ident => $before_id:literal, $before_title:literal, $before_family:ident;)* }
        after_tabs { $($after:ident => $after_id:literal, $after_title:literal, $after_family:ident;)* }
        git { $($git:ident => $git_id:literal, $git_title:literal;)* }
        last { $($last:ident => $last_id:literal, $last_title:literal, $last_family:ident;)* }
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

            /// Which family it is in: where running it goes.
            pub fn family(self) -> Family {
                match self {
                    $(Command::$before => Family::$before_family,)*
                    Command::SelectTab(_) => Family::Tabs,
                    $(Command::$after => Family::$after_family,)*
                    Command::Git(_) | Command::GitMenu(_) => Family::Git,
                    $(Command::$last => Family::$last_family,)*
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
        Jump => "jump", "Jump anywhere", App;
        NewTab => "tab.new", "New tab", Tabs;
        NewTabMenu => "tab.new-menu", "New tab: a terminal or an agent", App;
        NewSession => "session.new", "New session", Tabs;
        NewWindow => "window.new", "New window", Windows;
        CloseWindow => "window.close", "Close window", Windows;
        NextWindow => "window.next", "Next window", Windows;
        PreviousWindow => "window.previous", "Previous window", Windows;
        FocusWindow => "window.focus", "Go to window", Windows;
        TabToNewWindow => "tab.to-new-window", "Move tab to new window", Windows;
        TabToWindow => "tab.to-window", "Move tab to window", Windows;
        SplitRight => "pane.split-right", "Split right", Panes;
        SplitDown => "pane.split-down", "Split down", Panes;
        NextPane => "pane.next", "Next pane", Panes;
        PreviousPane => "pane.previous", "Previous pane", Panes;
        ClosePane => "pane.close", "Close pane", Panes;
        ZoomPane => "pane.zoom", "Zoom pane", Panes;
        PaneToTab => "pane.to-tab", "Move pane to a tab of its own", Panes;
        PaneToPrivate => "pane.to-private", "Move pane to a private session", Panes;
        EndTerminal => "terminal.end", "End terminal", Panes;
        // "Don't keep terminal" in Jump anywhere when the focused one
        // is kept (`Workspace::command_title`).
        KeepTerminal => "terminal.keep", "Keep terminal", Panes;
        TakeOrHandBack => "drive.take-or-hand-back", "Drive: take, ask, or hand back", People;
        Ask => "drive.ask", "Ask to drive", People;
        HandOver => "drive.hand-over", "Hand over to the asker", People;
        NotNow => "drive.not-now", "Not now: turn down an ask", People;
        Share => "session.share", "Share session", People;
        SessionHistory => "session.history", "Session history", People;
        Chat => "chat.toggle", "Chat", People;
        ExpandChat => "chat.expand", "Expand chat", People;
        CollapseChat => "chat.collapse", "Collapse chat", People;
        NextTab => "tab.next", "Next tab", Tabs;
        PreviousTab => "tab.previous", "Previous tab", Tabs;
        NextSession => "tab.next-session", "Next session's tabs", Tabs;
        PreviousSession => "tab.previous-session", "Previous session's tabs", Tabs;
    }
    after_tabs {
        Copy => "edit.copy", "Copy", Keys;
        Paste => "edit.paste", "Paste", Keys;
        SelectAll => "edit.select-all", "Select all", Keys;
        EchoSelection => "echo.selection", "Echo the selection", Keys;
        LineStart => "input.line-start", "Go to the start of the line", Keys;
        LineEnd => "input.line-end", "Go to the end of the line", Keys;
        DeleteToLineStart => "input.delete-to-line-start", "Delete to the start of the line", Keys;
        SendText => "input.send", "Send text", Keys;
        PreviousPrompt => "scroll.previous-prompt", "Scroll to the previous prompt", Keys;
        NextPrompt => "scroll.next-prompt", "Scroll to the next prompt", Keys;
        ScrollPageUp => "scroll.page-up", "Scroll up a page", Keys;
        ScrollPageDown => "scroll.page-down", "Scroll down a page", Keys;
        ScrollLineUp => "scroll.line-up", "Scroll up a line", Keys;
        ScrollLineDown => "scroll.line-down", "Scroll down a line", Keys;
        ScrollTop => "scroll.top", "Scroll to the top", Keys;
        ScrollBottom => "scroll.bottom", "Scroll to the bottom", Keys;
        ToggleSidebar => "sidebar.toggle", "Collapse or open the sidebar", App;
        StarMachine => "machine.star", "Star a machine", Machines;
        CollapseMachine => "machine.collapse", "Collapse or expand a machine", Machines;
        SetSsh => "machine.set-ssh", "SSH address for a machine", Machines;
        RemoveMachine => "machine.remove", "Remove a machine", Machines;
        RenameMachine => "machine.rename", "Rename a machine", Machines;
        UpdateMachine => "machine.update", "Update a machine", Machines;
        UpdateAll => "machine.update-all", "Update this machine and every server", Machines;
        MatchMachine => "machine.match", "Update a machine to match this one", Machines;
        LeaveShared => "session.leave", "Leave a shared session", People;
        ConnectMachine => "machine.connect", "Add a machine", Connect;
        OpenPairing => "pairing.open", "Let another device add this one", Connect;
        PairNearby => "connect.pair", "Add a machine nearby", Connect;
        AnswerPairing => "connect.answer", "Answer the pairing's code", Connect;
        LookNearby => "connect.look-again", "Look again for machines nearby", Connect;
        InstallMachine => "connect.install", "Install and connect a server", Connect;
        GoOn => "connect.go-on", "Answer an install's go-ahead", Connect;
        Linger => "connect.linger", "Answer whether its terminals keep running", Connect;
        AddMachineByKey => "connect.add-key", "Add a machine by its key", Connect;
        Settings => "settings.open", "Settings", App;
        SettingsMachines => "settings.machines", "Settings: Machines", App;
        AgentsView => "agents.view", "Agents view", App;
        SwitchTheme => "theme.switch", "Switch theme", App;
        OpenSession => "session.open", "Open session", Tabs;
        StartAgent => "agent.start", "Start an agent", App;
        FavouriteAgent => "agent.favourite", "Favourite agent", App;
        ToggleFolders => "machine.folders", "Show or hide a machine's folders", Files;
        ToggleFolder => "folder.toggle", "Expand or collapse a folder", Files;
        ToggleHidden => "folder.hidden", "Show or hide hidden files", Files;
        RefreshFolders => "folder.refresh", "Refresh folders", Files;
        OpenFile => "file.open", "Open file", Files;
        CopyPath => "file.copy-path", "Copy path", Files;
        NewTerminalIn => "folder.new-terminal", "New terminal tab in a folder", Files;
        Pin => "pin.add", "Pin a folder", Files;
        Unpin => "pin.remove", "Unpin", Files;
        OpenPin => "pin.open", "New terminal tab in a pin", Files;
        GroupPin => "pin.group", "Group a pin with another", Files;
        UngroupPin => "pin.ungroup", "Take a pin out of its group", Files;
        RenameGroup => "pin.rename-group", "Rename a group", Files;
        ViewerFind => "viewer.find", "Find in file", Files;
        ViewerFindNext => "viewer.find-next", "Find next", Files;
        ViewerReload => "viewer.reload", "Reload file", Files;
        TerminalFind => "terminal.find", "Find in terminal", Panes;
        TerminalFindNext => "terminal.find-next", "Find next in terminal", Panes;
        TerminalFindPrevious => "terminal.find-previous", "Find previous in terminal", Panes;
    }
    git {
        OpenChanges => "changes.open", "Show changes";
        SwitchBranch => "git.switch-branch", "Switch branch";
        CreateBranch => "git.create-branch", "Create branch";
        StageHunk => "changes.stage-hunk", "Stage hunk";
        UnstageHunk => "changes.unstage-hunk", "Unstage hunk";
        StageFile => "changes.stage-file", "Stage file";
        UnstageFile => "changes.unstage-file", "Unstage file";
        Commit => "changes.commit", "Commit staged files";
        NextFile => "changes.next-file", "Next changed file";
        PreviousFile => "changes.previous-file", "Previous changed file";
        NextHunk => "changes.next-hunk", "Next hunk";
        PreviousHunk => "changes.previous-hunk", "Previous hunk";
        ToggleLayout => "changes.layout", "Diff unified or side by side";
        ToggleCompare => "changes.compare", "Changes uncommitted or branch vs main";
    }
    last {
        OpenWorktrees => "worktrees.open", "Show worktrees", Machines;
        CleanUpWorktree => "worktrees.clean-up", "Clean up worktree", Machines;
        ForwardOpen => "forward.open", "Forward a port of a machine", Machines;
        ForwardStop => "forward.stop", "Stop forwarding a port", Machines;
    }
}
