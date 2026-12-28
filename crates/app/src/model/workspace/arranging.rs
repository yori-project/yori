//! Where the current window's blocks go, worked out from the model each
//! time it is asked and never kept: opening the sidebar, unfolding a machine
//! and holding its scroll within the new height all happen before the next
//! frame.

use super::Workspace;
use super::windows::WindowState;
use crate::model::blocks::{self, Ask, Asks, OwnParts, Places};
use crate::model::chat::panel::Shows;
use crate::model::{sidebar, sidebar_note, sidebar_top};

impl Workspace {
    /// Everything but what is in the sidebar: no row is laid out for it.
    pub fn outside(&self) -> Places {
        self.outside_with(sidebar_ask(self.win()))
    }

    /// The whole window, the sidebar's lists by the rows they have now.
    pub fn places(&self) -> Places {
        self.with_lists(sidebar_ask(self.win()))
    }

    /// As [`Workspace::places`], with the sidebar as it opens from the rail:
    /// its lists keep their scroll while the rail shows.
    pub(super) fn places_unfolded(&self) -> Places {
        self.with_lists(Ask::Held(self.win().sidebar_width))
    }

    /// The sidebar alone in `window`, which asks for `ask`: nothing beside
    /// the panes takes room from it.
    pub(super) fn sidebar_with(&self, window: &WindowState, ask: Ask) -> Places {
        let asks = Asks::default().with(blocks::SIDEBAR, ask);
        blocks::arrange(&self.blocks, window.window, &asks)
    }

    fn outside_with(&self, sidebar: Ask) -> Places {
        blocks::arrange(&self.blocks, self.win().window, &self.outside_asks(sidebar))
    }

    fn outside_asks(&self, sidebar: Ask) -> Asks {
        let shown = |ask: Option<Ask>| ask.unwrap_or(Ask::Closed);
        let chat = self.chat_shown().map(|(_, panel)| match panel.shows {
            Shows::Open => Ask::Usual,
            Shows::Expanded => Ask::Expanded,
        });
        // One of the two shows, the chat first, though it have no room.
        let shells = chat.is_none() && self.shells_shown().is_some();
        let extension = self.win().panel.side_visible();
        Asks::default()
            .with(blocks::SIDEBAR, sidebar)
            .with(blocks::CHAT, shown(chat))
            .with(blocks::SHELLS, shown(shells.then_some(Ask::Usual)))
            .with(blocks::EXTENSION, shown(extension.then_some(Ask::Usual)))
    }

    /// The window with its sidebar as it asks, its lists too unless it is folded.
    fn with_lists(&self, sidebar: Ask) -> Places {
        let outside = self.outside_with(sidebar);
        if outside.get(blocks::SIDEBAR).is_none_or(|place| place.folded) {
            return outside;
        }
        let (_, machines) = sidebar::rows(self);
        let (agents, height) = sidebar::agent_rows(self);
        let mut asks = self
            .outside_asks(sidebar)
            .with(blocks::MACHINES, Ask::Content(machines))
            .with(blocks::AGENTS, if agents.is_empty() { Ask::Closed } else { Ask::Content(height) })
            .with(blocks::ACCOUNT, Ask::Chosen(sidebar::FOOTER + sidebar_note::room(self)));
        let top = sidebar_top::rows_top(self, &outside);
        asks.keep(blocks::SIDEBAR.into(), OwnParts { top, bottom: 0.0 });
        blocks::arrange(&self.blocks, self.win().window, &asks)
    }
}

/// What the person chose for `window`'s sidebar.
pub(super) fn sidebar_ask(window: &WindowState) -> Ask {
    match (window.sidebar_visible, window.sidebar_asked_open) {
        (false, _) => Ask::Folded,
        (true, false) => Ask::Chosen(window.sidebar_width),
        (true, true) => Ask::Held(window.sidebar_width),
    }
}
