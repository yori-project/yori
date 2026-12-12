//! The families commands fall in: what running one goes through, each
//! family's commands handled together.

/// A command's family ([`super::Command::family`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// The app's own: Jump anywhere, the settings tab, the Agents view,
    /// the theme, the favourite agent, the new-tab menu, the sidebar.
    App,
    /// The app's windows, and a tab moved to one.
    Windows,
    /// Tabs and sessions: a new one, one shown, stepped to or opened.
    Tabs,
    /// Panes and their terminals: split, stepped between, closed, zoomed,
    /// moved, found in, ended or kept.
    Panes,
    /// A session's people: control, sharing, leaving one shared with you,
    /// its history and its chat.
    People,
    /// Machines: starred, collapsed, removed, renamed, updated, their SSH
    /// address, their worktrees and their forwards.
    Machines,
    /// Adding a machine: pairing, nearby machines, installing over SSH,
    /// adding by key.
    Connect,
    /// Folders, files, pins and the file viewer.
    Files,
    /// The changes view, the branch switcher and the git menu.
    Git,
    /// Keys for the program, the selection, scrolling, copy and paste.
    Keys,
}
