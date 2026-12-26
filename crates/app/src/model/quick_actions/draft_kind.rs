//! Action kind and pane execution choices offered in Settings → Quick actions.

use super::{Agent, ChosenIcon, Does, Glyph, Opens, Placed, Runs, Tint};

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
    /// All six kinds in form order.
    pub const ALL: [ActionKind; 6] = [
        ActionKind::Snippet,
        ActionKind::Agent,
        ActionKind::Panel,
        ActionKind::Extension,
        ActionKind::Builtin,
        ActionKind::Group,
    ];

    /// All five single-action kinds offered in the Action editor.
    pub const SINGLE_ALL: [ActionKind; 5] =
        [ActionKind::Snippet, ActionKind::Agent, ActionKind::Panel, ActionKind::Extension, ActionKind::Builtin];

    /// Whether this kind uses the custom icon & tint picker in Settings.
    pub fn has_icon_picker(self) -> bool {
        matches!(self, ActionKind::Snippet | ActionKind::Group)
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

    /// Stable key for automation/state.
    pub fn key(self) -> &'static str {
        match self {
            ActionKind::Snippet => "snippet",
            ActionKind::Agent => "agent",
            ActionKind::Panel => "panel",
            ActionKind::Extension => "extension",
            ActionKind::Builtin => "builtin",
            ActionKind::Group => "group",
        }
    }
}

/// Tabs in the Group editor's inline "Add directly to this group" picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GroupAddTab {
    /// Catalog agents (Claude Code, Codex, Antigravity, …).
    #[default]
    Agents,
    /// Saved snippets.
    Snippets,
    /// Built-in panels (Changes, Worktrees, …).
    Panels,
    /// Installed extensions.
    Extensions,
    /// Existing quick actions and built-ins.
    Actions,
}

impl GroupAddTab {
    /// All tabs in display order.
    pub const ALL: [GroupAddTab; 5] = [
        GroupAddTab::Agents,
        GroupAddTab::Snippets,
        GroupAddTab::Panels,
        GroupAddTab::Extensions,
        GroupAddTab::Actions,
    ];

    /// Display label in the group picker.
    pub fn label(self) -> &'static str {
        match self {
            GroupAddTab::Agents => "Agents",
            GroupAddTab::Snippets => "Snippets",
            GroupAddTab::Panels => "Panels",
            GroupAddTab::Extensions => "Extensions",
            GroupAddTab::Actions => "My actions",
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
            InPane::Send => "Send to pane",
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

    pub(super) fn from_opens(opens: Opens) -> InPane {
        match opens {
            Opens::NewTab => InPane::NewTab,
            Opens::SplitRight => InPane::SplitRight,
            Opens::SplitDown => InPane::SplitDown,
        }
    }
}

pub(super) fn unpack_does(does: &Does) -> (ActionKind, String, Vec<Placed>, InPane, ChosenIcon, Tint) {
    match does {
        Does::Snippet { id, runs, icon, tint } => {
            let in_pane = match runs {
                Runs::Sent => InPane::Send,
                Runs::In(opens) => InPane::from_opens(*opens),
            };
            (ActionKind::Snippet, id.clone(), Vec::new(), in_pane, icon.clone(), *tint)
        }
        Does::Agent { agent, opens } => {
            let target = match agent {
                Agent::Favourite => "favourite".into(),
                Agent::Entry(id) => id.clone(),
            };
            (
                ActionKind::Agent,
                target,
                Vec::new(),
                InPane::from_opens(*opens),
                ChosenIcon::Glyph(Glyph::Bolt),
                Tint::Lime,
            )
        }
        Does::Panel(panel) => (
            ActionKind::Panel,
            panel.word().into(),
            Vec::new(),
            InPane::NewTab,
            ChosenIcon::Glyph(Glyph::Bolt),
            Tint::Lime,
        ),
        Does::Extension(repo) => (
            ActionKind::Extension,
            repo.clone(),
            Vec::new(),
            InPane::NewTab,
            ChosenIcon::Glyph(Glyph::Bolt),
            Tint::Lime,
        ),
        Does::Builtin(builtin) => (
            ActionKind::Builtin,
            builtin.word().into(),
            Vec::new(),
            InPane::NewTab,
            ChosenIcon::Glyph(Glyph::Bolt),
            Tint::Lime,
        ),
        Does::Group { items, icon, tint } => {
            (ActionKind::Group, String::new(), items.clone(), InPane::NewTab, icon.clone(), *tint)
        }
    }
}
