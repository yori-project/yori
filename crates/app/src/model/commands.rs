//! Every command the app has, with the one id that Jump anywhere,
//! `keys.toml` and the automation socket's `do` all use.

mod git;
mod names;

pub use git::Git;

/// One command. Its id never changes once shipped: `keys.toml` files name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    /// Open Jump anywhere, or close it when it's open.
    Jump,
    /// A new tab: a new terminal in this tab's session where the daemon
    /// has sessions of several terminals, else a new session.
    NewTab,
    /// A new session, in a new tab of this window (⌘⇧N).
    NewSession,
    /// A new window with a new session in it (⌘N).
    NewWindow,
    /// Close a window (else this one) with its tabs, asking first when a
    /// terminal would end; the last one quits.
    CloseWindow,
    /// The next window, in the order they were opened.
    NextWindow,
    /// The previous window.
    PreviousWindow,
    /// Bring a window forward. Needs the window (`w2`).
    FocusWindow,
    /// Move the tab shown (or the one named) to a new window of its own.
    TabToNewWindow,
    /// Move the tab shown (or the one named) to another window. Needs the
    /// window (`w2`), then the tab.
    TabToWindow,
    /// Show tab 1–9.
    SelectTab(u8),
    /// Show the next tab, wrapping.
    NextTab,
    /// Show the previous tab, wrapping.
    PreviousTab,
    /// Show the next session's group's first tab, wrapping.
    NextSession,
    /// Show the previous session's group's first tab, wrapping.
    PreviousSession,
    /// Split the focused pane: a new terminal to its right (⌘D).
    SplitRight,
    /// Split the focused pane: a new terminal below it (⌘⇧D).
    SplitDown,
    /// Focus the next pane in reading order, wrapping within the tab.
    NextPane,
    /// Focus the previous pane in reading order, wrapping within the tab.
    PreviousPane,
    /// Close the focused pane; the last pane anyone has on its terminal
    /// ends it.
    ClosePane,
    /// End the focused pane's terminal, after asking.
    EndTerminal,
    /// Keep the focused pane's terminal, or no longer keep it: kept, it comes
    /// back as a shell after a reboot.
    KeepTerminal,
    /// What the focused pane's bar offers: an Owner takes,
    /// an Editor asks (and, asking, cancels), the driver hands back to
    /// whoever drove before.
    TakeOrHandBack,
    /// Ask to drive the focused pane's terminal, never taking it: an
    /// Owner who'd rather ask.
    Ask,
    /// Hand the focused pane's terminal over: to the
    /// person named, who watches it and may drive, else to the first who
    /// asks (⌘Y).
    HandOver,
    /// Turn down an ask of the focused pane's terminal, "Not now": the person
    /// named, else the first who asks.
    NotNow,
    /// Open the Share dialog of the focused pane's session:
    /// for an Owner of its machine.
    Share,
    /// Open the session history tab of the focused pane's session, or go to
    /// it: for an Owner of its machine. Optionally the
    /// session's id (and its machine, if not this one) instead.
    SessionHistory,
    /// The focused pane's session's chat panel: opened,
    /// its composer taking the keyboard; closed when its composer has it.
    Chat,
    /// Expand the chat panel shown, or put it back beside the panes.
    ExpandChat,
    /// Collapse the chat panel shown: it closes.
    CollapseChat,
    /// Collapse the sidebar to the rail, or open it again.
    ToggleSidebar,
    /// Star a machine: new sessions (⌘N) start there.
    /// Needs the machine (its name or id).
    StarMachine,
    /// Collapse a machine's row in the sidebar, or expand it. Needs
    /// the machine.
    CollapseMachine,
    /// Stop dialing a machine, after asking (its "Remove…"; any
    /// machine). Needs the machine.
    RemoveMachine,
    /// Call a machine something else here, by its
    /// fingerprint. Needs the machine and the name.
    RenameMachine,
    /// Update a machine to a release, the latest unless a version is given.
    /// Needs the machine.
    UpdateMachine,
    /// Update this machine to the latest release, then every server to
    /// match it.
    UpdateAll,
    /// Update another machine to this machine's version.
    /// Needs the machine.
    MatchMachine,
    /// Open the SSH address card for a machine: to give it
    /// the address this home opens its folders in an editor over, or
    /// change it. Needs the machine.
    SetSsh,
    /// Leave a session shared with you, after asking, and forget its
    /// machine if it gives you nothing else. Needs the machine and
    /// the session's id.
    LeaveShared,
    /// Add a machine ("+ Add machine"): open its card over the window.
    ConnectMachine,
    /// Open this machine's pairing window, for another device to pair
    /// with: its code shows in Add a machine's card.
    OpenPairing,
    /// Pair with a machine found nearby (Connect's "Pair"). Needs its name
    /// (or its fingerprint).
    PairNearby,
    /// Answer the pairing's code: `yes` ("The codes match") or `no`
    /// ("They don't match"; before a code, "Cancel"). Needs the answer.
    AnswerPairing,
    /// Look for machines nearby again (Connect's "Look again").
    LookNearby,
    /// Connect (Over SSH): a terminal tab running `yori connect`.
    /// Needs the SSH address, and optionally a name.
    InstallMachine,
    /// Answer an SSH run's "Go on?": `yes` (Install) or `no` (Cancel), typed
    /// into its terminal. Needs the answer.
    GoOn,
    /// Answer an SSH run's lingering question: `yes` (Keep them running)
    /// or `no` (Not now). Needs the answer.
    Linger,
    /// Dial a machine by its pasted key from now on. Needs the key and its
    /// address, and optionally a name.
    AddMachineByKey,
    /// Open the settings tab, or go to it.
    Settings,
    /// Open the settings tab on Machines, or go to it.
    SettingsMachines,
    /// Open the Agents view, or go to it: no key of its own.
    AgentsView,
    /// Switch theme: needs `dark`, `light`, `system` or a theme
    /// file's name; Jump anywhere lists one for each.
    SwitchTheme,
    /// Go to a session's tab, or open its terminals in a new tab.
    /// Needs the session's id.
    OpenSession,
    /// Copy the focused pane's selection as plain text; nothing without one.
    Copy,
    /// Paste the clipboard into the focused pane's program, while driving.
    Paste,
    /// Select the focused pane's screen and scrollback.
    SelectAll,
    /// Read the focused pane's selection aloud, in place of anything
    /// being read; with nothing selected, stop the voice.
    EchoSelection,
    // Line keys: bytes for the focused
    // pane's program, sent as a key is (only while driving, or as the
    // first key when nobody drives, D26).
    /// Ctrl+A: the start of the line, in a shell (⌘← on macOS).
    LineStart,
    /// Ctrl+E: the end of the line, in a shell (⌘→ on macOS).
    LineEnd,
    /// Ctrl+U: delete back to the start of the line, in a shell (⌘⌫ on macOS).
    DeleteToLineStart,
    /// Send text of your own to the focused pane's program, as typed
    /// (`keys.toml`'s `{ send = "…" }`). Needs the text.
    SendText,
    // The pane's own view (each client's own scroll); nothing is
    // sent, so these work while watching too.
    /// Scroll the view to the previous prompt the shell marked (⌘↑ on macOS).
    PreviousPrompt,
    /// Scroll the view to the next prompt the shell marked (⌘↓ on macOS).
    NextPrompt,
    /// Scroll the view up a page.
    ScrollPageUp,
    /// Scroll the view down a page.
    ScrollPageDown,
    /// Scroll the view up a line.
    ScrollLineUp,
    /// Scroll the view down a line.
    ScrollLineDown,
    /// Scroll the view to the oldest line of the scrollback.
    ScrollTop,
    /// Scroll the view back to the live screen.
    ScrollBottom,
    // Files. Each needs its machine (its name or id)
    // and, but `machine.folders`, `folder.hidden` and `folder.refresh`, a
    // folder or file: its path from that machine's home, or absolute.
    /// Show a machine's folders in the sidebar (its Pinned and "~ (all
    /// folders)"), or hide them: its folders button.
    ToggleFolders,
    /// Expand a folder of the tree, or collapse it; `~` (or nothing
    /// after the machine) is "~ (all folders)".
    ToggleFolder,
    /// Show hidden entries in a machine's tree, or hide them again.
    ToggleHidden,
    /// Read every expanded folder on screen again (the folders' "Refresh").
    RefreshFolders,
    /// Open a file in a viewer tab, read-only, or go to its tab.
    OpenFile,
    /// Copy a folder's or file's path there (its "Copy path").
    CopyPath,
    /// A new terminal tab in a folder (a folder's "New terminal tab here").
    NewTerminalIn,
    /// Pin a folder.
    Pin,
    /// Unpin a pin.
    Unpin,
    /// A pin's quick action: a new terminal tab in its folder, in the
    /// session named after it there, else a new session started there.
    OpenPin,
    /// A pin's click: its folder's files shown under it, or hidden.
    PinFiles,
    /// Drag a pin onto another (its folder, then the other's): they make a
    /// group, or it joins the other's group.
    GroupPin,
    /// Drag a pin out of its group.
    UngroupPin,
    /// Rename the group a pin is in: the pin's folder, then the name.
    RenameGroup,
    /// Find text in the viewer shown: the text; nothing ends the search.
    ViewerFind,
    /// Go to the next match of the viewer's search.
    ViewerFindNext,
    /// Read the viewer's file again (the viewer's "Reload").
    ViewerReload,
    /// Save the focused file editor's changes to its machine's daemon (⌘S).
    ViewerSave,
    /// Overwrite the file on disk after a stamp conflict.
    ViewerOverwrite,
    /// Open find on the focused terminal pane, its words selected; with text,
    /// find that.
    TerminalFind,
    /// Go to the next match of the focused pane's find, wrapping.
    TerminalFindNext,
    /// Go to the previous match of the focused pane's find, wrapping.
    TerminalFindPrevious,
    /// Zoom the focused pane to fill its tab, or zoom it back: this device's
    /// own.
    ZoomPane,
    /// Move the focused pane (or the one named) out of its split into a
    /// tab of its own, right after its tab: a solo
    /// session's only. No default key.
    PaneToTab,
    /// Move the focused pane's terminal (or the named pane's) out of its
    /// shared session into a private session of this person's own: its machine
    /// decides (a session's Owner only). No default key.
    PaneToPrivate,
    /// Open the new-tab menu, or close it: a terminal, then the agents
    /// installed on the focused pane's machine, numbered 1–9.
    NewTabMenu,
    /// Start an agent from the catalog in a new tab of the focused pane's
    /// session, in its folder. Needs the agent's catalog id.
    StartAgent,
    /// Pick the favourite agent, a pin's agent quick action where it's
    /// installed: written to `settings.toml` as `agent`.
    /// Needs its catalog id, or `most-used` for none.
    FavouriteAgent,
    /// The changes view and the branch switcher's commands.
    Git(Git),
    /// The git menu's commands.
    GitMenu(super::git_commands::GitCommand),
    /// Open a machine's worktrees tab, or go to it:
    /// the machine named, else the focused pane's, else this one.
    OpenWorktrees,
    /// Open Clean up's dialog for a worktree: the one at
    /// the path given, else the one selected. It asks first.
    CleanUpWorktree,
    /// Forward a machine's port here: `<machine> <port>`; with only the
    /// machine, its card takes the port.
    ForwardOpen,
    /// Stop forwarding a machine's port: `<machine> <port>`.
    ForwardStop,
    /// Run a snippet in the focused terminal, its Enter with it. Needs its id.
    RunSnippet,
    /// Make a snippet of the focused pane's selection, in Settings.
    CreateSnippet,
    /// Run a quick action (user id or `builtin:<id>`) as Jump anywhere would. Needs its id.
    RunQuickAction,
    /// Copy an SVG or PNG into `icons/actions/` and pick it in an open draft. Needs its path.
    AddQuickActionIcon,
    /// Open the interactive quick start guide in the current window.
    QuickStart,
    /// Search and manage extensions.
    Extensions,
}

/// Which part of the app runs a command: each has its own `Workspace`
/// method, and [`Command::group`] says each command's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandGroup {
    /// The app's windows and the views it opens.
    Window,
    /// Which tab and session is shown, the new-tab menu and the sidebar.
    Tab,
    /// The focused pane, and what it shows.
    Pane,
    /// What is typed into the focused terminal, snippets among it, and its
    /// scrolling.
    Typing,
    /// The machines.
    Machine,
    /// Connecting a machine.
    Connect,
    /// The folder trees.
    Folder,
    /// The pins.
    Pin,
    /// The file viewer.
    Viewer,
}

impl Command {
    /// Whether holding its key down runs it again with each repeat. A
    /// paste doesn't: a held ⌘V would queue the clipboard again and again;
    /// nor does text of your own or a snippet (a held key would run a
    /// command again).
    pub fn repeats(self) -> bool {
        !matches!(
            self,
            Command::Paste
                | Command::SendText
                | Command::RunSnippet
                | Command::CreateSnippet
                | Command::RunQuickAction
                | Command::AddQuickActionIcon
        )
    }

    /// Whether it is keys for the focused pane's program (a line key, a
    /// text key): only a terminal's. Where a field, a card or a menu has
    /// the keyboard, or a viewer or a changes view has the focus, its key
    /// is as if unbound, so ⌘⌫ in a field never wipes the shell's line.
    pub fn for_program(self) -> bool {
        matches!(self, Command::LineStart | Command::LineEnd | Command::DeleteToLineStart | Command::SendText)
    }

    /// Whether it needs an argument (so a key can't run it alone).
    pub fn needs_argument(self) -> bool {
        if let Command::GitMenu(g) = self {
            return g.needs_argument();
        }
        matches!(
            self,
            Command::OpenSession
                | Command::FocusWindow
                | Command::TabToWindow
                | Command::SwitchTheme
                | Command::StarMachine
                | Command::CollapseMachine
                | Command::RemoveMachine
                | Command::RenameMachine
                | Command::UpdateMachine
                | Command::MatchMachine
                | Command::SetSsh
                | Command::LeaveShared
                | Command::StartAgent
                | Command::FavouriteAgent
                | Command::ToggleFolders
                | Command::ToggleFolder
                | Command::ToggleHidden
                | Command::OpenFile
                | Command::CopyPath
                | Command::NewTerminalIn
                | Command::Pin
                | Command::Unpin
                | Command::OpenPin
                | Command::PinFiles
                | Command::GroupPin
                | Command::UngroupPin
                | Command::RenameGroup
                | Command::PairNearby
                | Command::AnswerPairing
                | Command::InstallMachine
                | Command::AddMachineByKey
                | Command::GoOn
                | Command::Linger
                | Command::SendText
                | Command::RunSnippet
                | Command::RunQuickAction
                | Command::AddQuickActionIcon
                | Command::Git(Git::CreateBranch)
                | Command::ForwardOpen
                | Command::ForwardStop
        )
    }
}

#[cfg(test)]
mod tests;
