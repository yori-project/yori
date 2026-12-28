//! Where a window's blocks go: what each asks for now, from what the person
//! chose, what is open and how long the lists are. Nothing here reads where
//! anything was placed, so a window can't change what it is arranged from.

use super::Workspace;
use super::windows::WindowState;
use crate::model::blocks::{self, Ask, Asks, Block, Length, Node, OwnParts, Places};
use crate::model::chat::panel::Shows;
use crate::model::layout::{PaneId, WindowId};
use crate::model::placement::{Given, Placement};
use crate::model::{sidebar, sidebar_note, sidebar_top};
use std::sync::Arc;

impl Workspace {
    /// The current window as it is arranged, but for how long its lists are:
    /// which blocks and panes it shows never goes by that.
    pub fn placement(&self) -> Arc<Placement> {
        self.win().placed.of(self.given_in(self.layout.current(), self.win()))
    }

    /// As [`Workspace::placement`], in window `window`.
    pub fn placement_of(&self, window: WindowId) -> Option<Arc<Placement>> {
        let state = self.view_of(window)?;
        Some(state.placed.of(self.given_in(window, state)))
    }

    /// The pane that has the keyboard in the current window: the one the
    /// person last chose there, while it is on screen. What is typed, pasted
    /// or said goes there and nowhere else.
    pub fn keyboard_pane(&self) -> Option<PaneId> {
        self.placement().keyboard()
    }

    /// Everything but what is in the lists: no row is laid out for it.
    pub fn outside(&self) -> Arc<Places> {
        self.placement().places()
    }

    /// The whole window, its lists by the rows they have now.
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

    fn given_in(&self, window: WindowId, state: &WindowState) -> Given {
        let tab = self.layout.active_in(window);
        let focus = tab.map(|tab| tab.stored_focus());
        let zoomed = focus.filter(|pane| state.zoomed == Some(*pane));
        Given {
            tree: self.blocks.clone(),
            size: state.window,
            asks: self.asks_in(window, state, sidebar_ask(state)),
            panes: zoomed.map_or_else(|| tab.map(|tab| tab.root.panes()).unwrap_or_default(), |pane| vec![pane]),
            focus,
        }
    }

    /// What the nodes of `window` ask for, its lists for no length yet.
    fn asks_in(&self, window: WindowId, state: &WindowState, sidebar: Ask) -> Asks {
        let chat = self.chat_shown_in(window).map(|(_, panel)| match panel.shows {
            Shows::Open => Ask::Usual,
            Shows::Expanded => Ask::Expanded,
        });
        // One of the two shows, the chat first, though it have no room.
        let shells = chat.is_none() && self.shells_shown_in(window).is_some();
        let open = Open { chat, shells, extension: state.panel.side_visible() };
        let mut asks = Asks::default();
        for node in self.blocks.walk() {
            if let Some(ask) = open.ask_of(node) {
                asks.ask(node.id.clone(), ask);
            }
        }
        asks.with(blocks::SIDEBAR, sidebar)
    }

    /// The current window with its sidebar as it asks, its lists too unless
    /// it is folded.
    fn with_lists(&self, sidebar: Ask) -> Places {
        let mut asks = self.asks_in(self.layout.current(), self.win(), sidebar);
        let outside = blocks::arrange(&self.blocks, self.win().window, &asks);
        if outside.get(blocks::SIDEBAR).is_none_or(|place| place.folded) {
            return outside;
        }
        let (_, machines) = sidebar::rows(self);
        let (agents, height) = sidebar::agent_rows(self);
        let top = sidebar_top::rows_top(self, &outside);
        asks = asks
            .with(blocks::MACHINES, Ask::Content(machines))
            .with(blocks::AGENTS, if agents.is_empty() { Ask::Closed } else { Ask::Content(height) })
            .with(blocks::ACCOUNT, Ask::Chosen(sidebar::FOOTER + sidebar_note::room(self)));
        asks.keep(blocks::SIDEBAR.into(), OwnParts { top, bottom: 0.0 });
        blocks::arrange(&self.blocks, self.win().window, &asks)
    }
}

/// What is open beside a window's panes.
struct Open {
    /// How the chat panel asks to show.
    chat: Option<Ask>,
    shells: bool,
    extension: bool,
}

impl Open {
    fn ask_of(&self, node: &Node) -> Option<Ask> {
        let shown = |open: bool| (!open).then_some(Ask::Closed);
        match node.block() {
            Some(Block::Chat) => Some(self.chat.unwrap_or(Ask::Closed)),
            Some(Block::Shells) => shown(self.shells),
            Some(Block::Extension) => shown(self.extension),
            _ => matches!(node.size, Length::Content { .. }).then_some(Ask::Content(0.0)),
        }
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
