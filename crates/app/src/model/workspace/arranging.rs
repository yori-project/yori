//! Where a window's blocks go: what each asks for now, from what the person
//! chose, what is open and how long the lists are. Nothing here reads where
//! anything was placed, so a window can't change what it is arranged from.

use super::Workspace;
use super::windows::{Change, WindowState};
use crate::model::blocks::{self, Ask, Asks, Block, Holds, Length, Node, OwnParts, Places, WithoutRoom};
use crate::model::chat::panel::Shows;
use crate::model::layout::{PaneId, WindowId};
use crate::model::placement::{Given, Placement};
use crate::model::sidebar::{self, CARD_PADDING};
use crate::model::{sidebar_note, sidebar_top};
use std::borrow::Cow;
use std::sync::Arc;

impl Workspace {
    /// The current window as it is arranged, but for how long its lists are:
    /// which blocks and panes it shows never goes by that, unless a list
    /// shares its room with them.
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
        let tree = self.tree();
        let asks = self.asks_in(self.layout.current(), self.win(), &tree);
        self.with_lists(&tree, asks)
    }

    /// As [`Workspace::places`], with the blocks from the window down to
    /// `wanted` as they open: a list keeps its scroll while it is folded.
    pub(super) fn places_unfolded(&self, wanted: &str) -> Places {
        let tree = self.tree();
        let mut asks = self.asks_in(self.layout.current(), self.win(), &tree);
        for node in tree.path_to(&|node| node.id.as_str() == wanted) {
            if asks.of(&node.id) == Some(Ask::Folded) || node.without_room == WithoutRoom::Fold {
                let change = self.win().change_of(node);
                asks.ask(node.id.clone(), change.unfolded(node));
            }
        }
        self.with_lists(&tree, asks)
    }

    /// The tree of the current window, at its width.
    pub(super) fn tree(&self) -> Arc<Node> {
        self.tree_in(self.win())
    }

    /// The first `block` of the current window's layout, whether it has room
    /// now or not: none where the layout has none, or every one is hidden.
    pub fn first_block(&self, block: Block) -> Option<Node> {
        self.first_block_in(self.win(), block)
    }

    /// As [`Workspace::first_block`], in `state`'s window.
    pub(super) fn first_block_in(&self, state: &WindowState, block: Block) -> Option<Node> {
        let tree = self.tree_in(state);
        let is_hidden = |node: &&Node| state.change_of(node).is_hidden(node);
        let found =
            |node: &&Node| node.block() == Some(block) && !tree.path_to(&|n| n.id == node.id).iter().any(is_hidden);
        tree.walk().find(found).cloned()
    }

    /// The tree `state`'s window shows, at its width.
    pub(super) fn tree_in(&self, state: &WindowState) -> Arc<Node> {
        let tree = state.tree.as_ref().unwrap_or(&self.layouts.yoris);
        match tree.at_width(state.window.0) {
            Cow::Borrowed(_) => tree.clone(),
            Cow::Owned(narrowed) => Arc::new(narrowed),
        }
    }

    /// Where the blocks of `state`'s window would be, were `node` changed as
    /// `change` says.
    pub(super) fn places_with(&self, state: &WindowState, node: &Node, change: Change) -> Places {
        let tree = self.tree_in(state);
        let mut asks = self.asks_in(self.layout.current(), state, &tree);
        asks.ask(node.id.clone(), change.ask(node).unwrap_or(Ask::Usual));
        blocks::arrange(&tree, state.window, &asks)
    }

    fn given_in(&self, window: WindowId, state: &WindowState) -> Given {
        let tab = self.layout.active_in(window);
        let focus = tab.map(|tab| tab.stored_focus());
        let zoomed = focus.filter(|pane| state.zoomed == Some(*pane));
        let tree = self.tree_in(state);
        Given {
            size: state.window,
            asks: self.asks_in(window, state, &tree),
            tree,
            panes: zoomed.map_or_else(|| tab.map(|tab| tab.root.panes()).unwrap_or_default(), |pane| vec![pane]),
            focus,
        }
    }

    /// What the nodes of `tree` ask for in `window`, a list for the length it
    /// was last measured at: none yet where only lists go by it.
    fn asks_in(&self, window: WindowId, state: &WindowState, tree: &Node) -> Asks {
        let chat = self.chat_shown_in(window).map(|(_, panel)| match panel.shows {
            Shows::Open => Ask::Usual,
            Shows::Expanded => Ask::Expanded,
        });
        // One of the two shows, the chat first, though it have no room.
        let shells = chat.is_none() && self.shells_shown_in(window).is_some();
        let open = Open { chat, shells, extension: state.panel.side_visible() };
        let mut asks = Asks::default();
        for node in tree.walk() {
            let asked = open.ask_of(node).or_else(|| state.change_of(node).ask(node));
            let content = || matches!(node.size, Length::Content { .. }).then_some(Ask::Content(0.0));
            if let Some(ask) = asked.or_else(content) {
                asks.ask(node.id.clone(), ask);
            }
        }
        for (id, length) in &state.list_lengths {
            if matches!(asks.of(id), None | Some(Ask::Content(_))) {
                asks.ask(id.clone(), Ask::Content(*length));
            }
        }
        for (stack, node) in state.blocks_turned() {
            asks.turn(stack.clone(), node.clone());
        }
        if let Some(room) = sidebar_top::buttons_room(state) {
            asks.keep_clear_of(room);
        }
        self.keep_own_parts(state, tree, &mut asks);
        asks
    }

    /// The current window, its lists as long as their rows are now.
    fn with_lists(&self, tree: &Node, mut asks: Asks) -> Places {
        for (id, ask) in self.list_asks(tree) {
            if matches!(asks.of(&id), None | Some(Ask::Content(_))) {
                asks.ask(id, ask);
            }
        }
        blocks::arrange(tree, self.win().window, &asks)
    }

    /// What each list in a column of `tree` asks for by its rows.
    fn list_asks(&self, tree: &Node) -> Vec<(blocks::NodeId, Ask)> {
        let columns = tree.walk().filter(|node| matches!(node.holds, Holds::Column(_)));
        let lists = columns.flat_map(|column| column.nodes().iter().map(move |list| (column, list)));
        lists.filter_map(|(column, list)| Some((list.id.clone(), self.list_ask(list, column)?))).collect()
    }

    fn list_ask(&self, list: &Node, column: &Node) -> Option<Ask> {
        let by_rows = matches!(list.size, Length::Content { .. });
        let own_card = if column.draws.card { 0.0 } else { 2.0 * CARD_PADDING };
        match list.block()? {
            Block::Account => {
                let height = sidebar::FOOTER + sidebar_note::room(self);
                let usual = (list.size == Length::Fixed(sidebar::FOOTER)).then_some(Ask::Chosen(height));
                usual.or(by_rows.then_some(Ask::Content(height)))
            }
            block if block.is_list() => {
                let (rows, height) = sidebar::list_rows(self, block, &list.draws);
                // One that takes what the others leave says its length too:
                // the others give way by it.
                Some(if by_rows && rows.is_empty() { Ask::Closed } else { Ask::Content(height + own_card) })
            }
            _ => None,
        }
    }

    /// Lay out the lists that share their room with blocks that are no list,
    /// whose places the terminals' sizes go by.
    pub fn measure_lists(&mut self) {
        let tree = self.tree();
        let shares = |column: &&Node| {
            let lists = |node: &Node| node.block().is_some_and(|b| b.is_list() || b == Block::Account);
            matches!(column.holds, Holds::Column(_)) && !column.nodes().iter().all(lists)
        };
        let shared = tree.walk().filter(shares).flat_map(|column| column.nodes().iter().map(move |n| (column, n)));
        let lengths = shared.filter_map(|(column, list)| match self.list_ask(list, column)? {
            Ask::Content(length) => Some((list.id.clone(), length)),
            _ => None,
        });
        self.win_mut().list_lengths = lengths.collect();
    }

    /// The room each column on a card keeps for itself: its head, or the
    /// card's padding.
    fn keep_own_parts(&self, state: &WindowState, tree: &Node, asks: &mut Asks) {
        for column in tree.walk().filter(|node| matches!(node.holds, Holds::Column(_))) {
            if !column.draws.card && column.draws.head.is_empty() {
                continue;
            }
            let ends_with_account = column.nodes().last().is_some_and(|node| node.block() == Some(Block::Account));
            let padding = if column.draws.card { CARD_PADDING } else { 0.0 };
            let top = match column.draws.head.is_empty() {
                true => column.inset.top + padding,
                false => sidebar_top::head_height(state, column.draws.head_level),
            };
            // The account has its own room under it, up to the slot's foot.
            let bottom = if ends_with_account { 0.0 } else { column.inset.bottom + padding };
            asks.keep(column.id.clone(), OwnParts { top, bottom });
        }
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
    /// What `node` asks for whatever the person changed about it.
    fn ask_of(&self, node: &Node) -> Option<Ask> {
        let closed = |open: bool| (!open).then_some(Ask::Closed);
        match node.block()? {
            Block::Chat => match self.chat {
                Some(Ask::Usual) => None,
                shown => Some(shown.unwrap_or(Ask::Closed)),
            },
            Block::Shells => closed(self.shells),
            Block::Extension => closed(self.extension),
            _ => None,
        }
    }
}
