//! Each command's id, title and group, in the order Jump anywhere lists
//! them: a row per command, so its id, its title, its group and its place
//! are said once.
//!
//! The rows make [`Command::all`], [`Command::id`], [`Command::title`] and
//! [`Command::group`]. The last three are matches over every command with
//! no catch-all: a command added to [`Command`] without a row here doesn't
//! compile.

use super::{Command, CommandGroup, Git};
use crate::language::{Said, Theirs, messages};
use crate::model::git_commands::GitCommand;

/// [`Command::all`], [`Command::id`], [`Command::title`] and
/// [`Command::group`] from a row per command (`Variant => "id", title,
/// Group;`, the title a text of the packs' `commands`), in Jump anywhere's
/// order: those before "Show tab 1" to "Show tab 9", those after them, the
/// changes view's and the branch switcher's ([`Git`], every one the pane's,
/// so their rows name no group), then, after the git menu's
/// ([`GitCommand`], which says its own), the last ones.
macro_rules! commands {
    (
        before_tabs { $($before:ident => $before_id:literal, $before_title:ident, $before_group:ident;)* }
        after_tabs { $($after:ident => $after_id:literal, $after_title:ident, $after_group:ident;)* }
        git { $($git:ident => $git_id:literal, $git_title:ident;)* }
        last { $($last:ident => $last_id:literal, $last_title:ident, $last_group:ident;)* }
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
            pub fn title(self) -> Said {
                match self {
                    $(Command::$before => messages::commands::$before_title().into(),)*
                    Command::SelectTab(n) => messages::commands::select_tab(Theirs::number(n)).into(),
                    $(Command::$after => messages::commands::$after_title().into(),)*
                    $(Command::Git(Git::$git) => messages::commands::$git_title().into(),)*
                    Command::GitMenu(g) => g.title(),
                    $(Command::$last => messages::commands::$last_title().into(),)*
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
        Jump => "jump", jump, Window;
        NewTab => "tab.new", new_tab, Window;
        NewBrowser => "tab.new-browser", new_browser, Window;
        NewTabMenu => "tab.new-menu", new_tab_menu, Tab;
        NewSession => "session.new", new_session, Window;
        NewWindow => "window.new", new_window, Window;
        CloseWindow => "window.close", close_window, Window;
        MinimizeWindow => "window.minimize", minimize_window, Window;
        MaximizeWindow => "window.maximize", maximize_window, Window;
        NextWindow => "window.next", next_window, Window;
        PreviousWindow => "window.previous", previous_window, Window;
        FocusWindow => "window.focus", focus_window, Window;
        TabToNewWindow => "tab.to-new-window", tab_to_new_window, Window;
        TabToWindow => "tab.to-window", tab_to_window, Window;
        SplitRight => "pane.split-right", split_right, Pane;
        SplitDown => "pane.split-down", split_down, Pane;
        NextPane => "pane.next", next_pane, Pane;
        PreviousPane => "pane.previous", previous_pane, Pane;
        ClosePane => "pane.close", close_pane, Pane;
        ZoomPane => "pane.zoom", zoom_pane, Pane;
        PaneToTab => "pane.to-tab", pane_to_tab, Pane;
        PaneToPrivate => "pane.to-private", pane_to_private, Pane;
        EndTerminal => "terminal.end", end_terminal, Pane;
        // "Don't keep terminal" in Jump anywhere when the focused one
        // is kept (`Workspace::command_title`).
        KeepTerminal => "terminal.keep", keep_terminal, Pane;
        ForkConversation => "terminal.fork-conversation", fork_conversation, Pane;
        TakeOrHandBack => "drive.take-or-hand-back", take_or_hand_back, Pane;
        Ask => "drive.ask", ask, Pane;
        HandOver => "drive.hand-over", hand_over, Pane;
        NotNow => "drive.not-now", not_now, Pane;
        Share => "session.share", share, Pane;
        SessionHistory => "session.history", session_history, Pane;
        Chat => "chat.toggle", chat, Pane;
        ExpandChat => "chat.expand", expand_chat, Pane;
        CollapseChat => "chat.collapse", collapse_chat, Pane;
        NextTab => "tab.next", next_tab, Tab;
        PreviousTab => "tab.previous", previous_tab, Tab;
        NextSession => "tab.next-session", next_session, Tab;
        PreviousSession => "tab.previous-session", previous_session, Tab;
    }
    after_tabs {
        Copy => "edit.copy", copy, Typing;
        Paste => "edit.paste", paste, Typing;
        SelectAll => "edit.select-all", select_all, Typing;
        EchoSelection => "echo.selection", echo_selection, Pane;
        MicToggle => "mic.toggle", mic_toggle, Pane;
        LineStart => "input.line-start", line_start, Typing;
        LineEnd => "input.line-end", line_end, Typing;
        DeleteToLineStart => "input.delete-to-line-start", delete_to_line_start, Typing;
        SendText => "input.send", send_text, Typing;
        PreviousPrompt => "scroll.previous-prompt", previous_prompt, Typing;
        NextPrompt => "scroll.next-prompt", next_prompt, Typing;
        ScrollPageUp => "scroll.page-up", scroll_page_up, Typing;
        ScrollPageDown => "scroll.page-down", scroll_page_down, Typing;
        ScrollLineUp => "scroll.line-up", scroll_line_up, Typing;
        ScrollLineDown => "scroll.line-down", scroll_line_down, Typing;
        ScrollTop => "scroll.top", scroll_top, Typing;
        ScrollBottom => "scroll.bottom", scroll_bottom, Typing;
        ToggleSidebar => "sidebar.toggle", toggle_sidebar, Tab;
        StarMachine => "machine.star", star_machine, Machine;
        CollapseMachine => "machine.collapse", collapse_machine, Machine;
        SetSsh => "machine.set-ssh", set_ssh, Machine;
        RemoveMachine => "machine.remove", remove_machine, Machine;
        RenameMachine => "machine.rename", rename_machine, Machine;
        UpdateMachine => "machine.update", update_machine, Machine;
        UpdateAll => "machine.update-all", update_all, Machine;
        MatchMachine => "machine.match", match_machine, Machine;
        LeaveShared => "session.leave", leave_shared, Machine;
        ConnectMachine => "machine.connect", connect_machine, Connect;
        OpenPairing => "pairing.open", open_pairing, Connect;
        PairNearby => "connect.pair", pair_nearby, Connect;
        AnswerPairing => "connect.answer", answer_pairing, Connect;
        LookNearby => "connect.look-again", look_nearby, Connect;
        InstallMachine => "connect.install", install_machine, Connect;
        GoOn => "connect.go-on", go_on, Machine;
        Linger => "connect.linger", linger, Machine;
        AddMachineByKey => "connect.add-key", add_machine_by_key, Connect;
        Settings => "settings.open", settings, Window;
        SettingsMachines => "settings.machines", settings_machines, Machine;
        AgentsView => "agents.view", agents_view, Window;
        SwitchTheme => "theme.switch", switch_theme, Window;
        TurnStack => "stack.turn", turn_stack, Window;
        SwitchLayout => "layout.switch", switch_layout, Window;
        HideBlock => "block.hide", hide_block, Window;
        ShowBlock => "block.show", show_block, Window;
        ResetLayout => "layout.reset", reset_layout, Window;
        SaveLayoutAs => "layout.save-as", save_layout_as, Window;
        DuplicateLayout => "layout.duplicate", duplicate_layout, Window;
        ChooseTerminal => "block.choose-terminal", choose_terminal, Window;
        ShowNothing => "block.show-nothing", show_nothing, Window;
        OpenInPanes => "block.open-in-panes", open_in_panes, Window;
        EditLanguageFile => "language.edit", edit_language_file, Window;
        OpenSession => "session.open", open_session, Tab;
        StartAgent => "agent.start", start_agent, Tab;
        FavouriteAgent => "agent.favourite", favourite_agent, Window;
        ToggleFolders => "machine.folders", toggle_folders, Folder;
        ToggleFolder => "folder.toggle", toggle_folder, Folder;
        ToggleHidden => "folder.hidden", toggle_hidden, Folder;
        RefreshFolders => "folder.refresh", refresh_folders, Folder;
        OpenFile => "file.open", open_file, Folder;
        CopyPath => "file.copy-path", copy_path, Folder;
        NewTerminalIn => "folder.new-terminal", new_terminal_in, Folder;
        Pin => "pin.add", pin, Pin;
        Unpin => "pin.remove", unpin, Pin;
        OpenPin => "pin.open", open_pin, Pin;
        PinFiles => "pin.files", pin_files, Pin;
        GroupPin => "pin.group", group_pin, Pin;
        UngroupPin => "pin.ungroup", ungroup_pin, Pin;
        RenameGroup => "pin.rename-group", rename_group, Pin;
        ViewerFind => "viewer.find", viewer_find, Viewer;
        ViewerFindNext => "viewer.find-next", viewer_find_next, Viewer;
        ViewerReload => "viewer.reload", viewer_reload, Viewer;
        ViewerSave => "viewer.save", viewer_save, Viewer;
        ViewerOverwrite => "viewer.overwrite", viewer_overwrite, Viewer;
        ViewerTogglePreview => "viewer.toggle-preview", viewer_toggle_preview, Viewer;
        TerminalFind => "terminal.find", terminal_find, Pane;
        TerminalFindNext => "terminal.find-next", terminal_find_next, Pane;
        TerminalFindPrevious => "terminal.find-previous", terminal_find_previous, Pane;
    }
    git {
        OpenChanges => "changes.open", open_changes;
        SwitchBranch => "git.switch-branch", switch_branch;
        CreateBranch => "git.create-branch", create_branch;
        StageHunk => "changes.stage-hunk", stage_hunk;
        UnstageHunk => "changes.unstage-hunk", unstage_hunk;
        StageFile => "changes.stage-file", stage_file;
        UnstageFile => "changes.unstage-file", unstage_file;
        StageAll => "changes.stage-all", stage_all;
        UnstageAll => "changes.unstage-all", unstage_all;
        DiscardFile => "changes.discard-file", discard_file;
        DiscardHunk => "changes.discard-hunk", discard_hunk;
        Commit => "changes.commit", commit;
        NextFile => "changes.next-file", next_file;
        PreviousFile => "changes.previous-file", previous_file;
        NextHunk => "changes.next-hunk", next_hunk;
        PreviousHunk => "changes.previous-hunk", previous_hunk;
        ToggleLayout => "changes.layout", toggle_layout;
        ToggleCompare => "changes.compare", toggle_compare;
    }
    last {
        OpenWorktrees => "worktrees.open", open_worktrees, Pane;
        CleanUpWorktree => "worktrees.clean-up", clean_up_worktree, Pane;
        ForwardOpen => "forward.open", forward_open, Machine;
        ForwardStop => "forward.stop", forward_stop, Machine;
        RunSnippet => "snippet.run", run_snippet, Typing;
        CreateSnippet => "snippet.create", create_snippet, Typing;
        RunQuickAction => "quick_action.run", run_quick_action, Window;
        AddQuickActionIcon => "quick_action.add-icon", add_quick_action_icon, Window;
        QuickStart => "quick-start.open", quick_start, Window;
        Setup => "setup.open", open_setup, Window;
        Extensions => "extensions.open", extensions, Window;
    }
}
