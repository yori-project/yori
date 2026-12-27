//! Action kind and pane execution choices offered in Settings → Quick actions.

use super::{Does, Opens};

/// The six quick action kinds offered in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionKind {
    /// Run a saved snippet.
    Snippet,
    /// Launch a catalog agent (or the favourite agent).
    Agent,
    /// Open one of Yori's built-in panels.
    Panel,
    /// Open or toggle an installed extension.
    Extension,
    /// Trigger one of Yori's built-in actions.
    Builtin,
    /// Open a vertical hover dropdown of sub-actions.
    Group,
}

impl ActionKind {
    /// The kind of action `does` is.
    pub fn of(does: &Does) -> ActionKind {
        match does {
            Does::Snippet { .. } => ActionKind::Snippet,
            Does::Agent { .. } => ActionKind::Agent,
            Does::Panel(_) => ActionKind::Panel,
            Does::Extension(_) => ActionKind::Extension,
            Does::Builtin(_) => ActionKind::Builtin,
            Does::Group { .. } => ActionKind::Group,
        }
    }

    /// Its name for several, as a heading says it.
    pub fn plural(self) -> &'static str {
        match self {
            ActionKind::Snippet => "Snippets",
            ActionKind::Agent => "Agents",
            ActionKind::Panel => "Panels",
            ActionKind::Extension => "Extensions",
            ActionKind::Builtin => "Built-in",
            ActionKind::Group => "Groups",
        }
    }

    /// Label shown in Settings.
    pub fn label(self) -> &'static str {
        match self {
            ActionKind::Snippet => "Snippet",
            ActionKind::Agent => "Agent",
            ActionKind::Panel => "Panel",
            ActionKind::Extension => "Extension",
            ActionKind::Builtin => "Built-in",
            ActionKind::Group => "Group",
        }
    }
}

/// Pane execution choice in Settings (snippets take all four; agents take the
/// three opening choices).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InPane {
    /// Send into the focused terminal pane (snippets only).
    Send,
    /// Open in a new tab.
    NewTab,
    /// Open in a right split.
    SplitRight,
    /// Open in a bottom split.
    SplitDown,
}

impl InPane {
    /// Choices for snippets.
    pub const FOR_SNIPPET: [InPane; 4] = [InPane::Send, InPane::NewTab, InPane::SplitRight, InPane::SplitDown];
    /// Choices for agents (cannot send into an existing pane).
    pub const FOR_AGENT: [InPane; 3] = [InPane::NewTab, InPane::SplitRight, InPane::SplitDown];

    /// Label shown in Settings.
    pub fn label(self) -> &'static str {
        match self {
            InPane::Send => "This pane",
            InPane::NewTab => "New tab",
            InPane::SplitRight => "Split right",
            InPane::SplitDown => "Split down",
        }
    }

    /// File/state word.
    pub fn key(self) -> &'static str {
        match self {
            InPane::Send => "send",
            InPane::NewTab => "new-tab",
            InPane::SplitRight => "split-right",
            InPane::SplitDown => "split-down",
        }
    }

    pub(super) fn as_opens(self) -> Opens {
        match self {
            InPane::Send | InPane::NewTab => Opens::NewTab,
            InPane::SplitRight => Opens::SplitRight,
            InPane::SplitDown => Opens::SplitDown,
        }
    }

    /// Where `opens` is.
    pub fn from_opens(opens: Opens) -> InPane {
        match opens {
            Opens::NewTab => InPane::NewTab,
            Opens::SplitRight => InPane::SplitRight,
            Opens::SplitDown => InPane::SplitDown,
        }
    }
}
