//! The panes of the windows' `terminal` blocks: which terminal each shows,
//! kept with the window whatever layout it shows, so that switching layouts
//! attaches nothing again.

use super::super::super::blocks::{Block, Node, NodeId};
use super::super::super::layout::{PaneId, Rect, WindowId};
use super::super::super::machines::Place;
use super::super::{Effect, Said, Workspace};
use super::WindowState;
use crate::language::Theirs;
use crate::language::messages::refusals;
use crate::model::layouts::names;
use crate::model::pane::Status;
use std::collections::BTreeSet;
use yori_client::TerminalId;

/// The most terminals attached for `terminal` blocks alone: a layout may have
/// a thousand of them, and a machine's connection has room for far fewer.
const MOST_ATTACHED: usize = 64;

/// Which terminal a `terminal` block shows.
#[derive(Debug, Clone, Eq)]
pub(in super::super) enum Shows {
    /// The agent last picked in the window.
    Picked,
    /// The one chosen for that block of the layout of that name.
    Chosen {
        /// The layout's name.
        layout: String,
        /// The block.
        node: NodeId,
    },
}

impl PartialEq for Shows {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Picked, Self::Picked) => true,
            (Self::Chosen { layout, node }, Self::Chosen { layout: name, node: id }) => {
                node == id && names::same(layout, name)
            }
            _ => false,
        }
    }
}

/// A pane in none of a window's tabs.
#[derive(Debug, Clone)]
struct BlockPane {
    shows: Shows,
    pane: PaneId,
    /// The session its terminal is in.
    place: Place,
}

/// What a window's `terminal` blocks were given to show.
#[derive(Debug, Default)]
pub(in super::super) struct BlockPanes(Vec<BlockPane>);

impl BlockPanes {
    pub(in super::super) fn of(&self, shows: &Shows) -> Option<PaneId> {
        self.0.iter().find(|given| given.shows == *shows).map(|given| given.pane)
    }

    /// What each was given: what it shows, its pane and that one's session.
    pub(in super::super) fn given(&self) -> impl Iterator<Item = (&Shows, PaneId, &Place)> {
        self.0.iter().map(|given| (&given.shows, given.pane, &given.place))
    }

    fn holds(&self, pane: PaneId) -> bool {
        self.0.iter().any(|given| given.pane == pane)
    }
}

impl WindowState {
    /// Each `terminal` block of `tree`, the layout this window shows, with
    /// which terminal it shows.
    pub(in super::super) fn terminal_blocks(&self, tree: &Node) -> Vec<(NodeId, Shows)> {
        let blocks = tree.walk().filter(|node| node.block() == Some(Block::Terminal));
        let shows = |node: &Node| match node.draws.shows_chosen {
            true => Shows::Chosen { layout: self.layout.showing().to_string(), node: node.id.clone() },
            false => Shows::Picked,
        };
        blocks.map(|node| (node.id.clone(), shows(node))).collect()
    }
}

impl Workspace {
    /// The pane of each `terminal` block that `state`'s window shows, for
    /// those that were given a terminal.
    pub(in super::super) fn panes_in_blocks(&self, state: &WindowState) -> Vec<(NodeId, PaneId)> {
        if state.block_panes.0.is_empty() {
            return Vec::new();
        }
        let blocks = state.terminal_blocks(&self.tree_in(state));
        blocks.into_iter().filter_map(|(node, shows)| Some((node, state.block_panes.of(&shows)?))).collect()
    }

    /// The window one of whose `terminal` blocks shows `pane`, in the layout
    /// it has now or in another.
    pub(in super::super) fn window_of_block(&self, pane: PaneId) -> Option<WindowId> {
        self.windows().find(|(_, state)| state.block_panes.holds(pane)).map(|(window, _)| window)
    }

    /// The window that has `pane`, in a tab or a `terminal` block.
    pub(crate) fn window_showing(&self, pane: PaneId) -> Option<WindowId> {
        self.layout.window_of_pane(pane).or_else(|| self.window_of_block(pane))
    }

    /// Whether `pane` is currently shown in the active window's live layout
    /// (in a tab when the layout has a `Panes` block, or in an active `terminal` block).
    pub(crate) fn pane_in_current_window_layout(&self, pane: PaneId) -> bool {
        let current = self.layout.current();
        let Some(state) = self.view_of(current) else { return false };
        let in_tab = self.layout.window_of_pane(pane) == Some(current) && self.tree_in(state).has(Block::Panes);
        in_tab || self.panes_in_blocks(state).iter().any(|(_, id)| *id == pane)
    }

    /// The session of the terminal that `pane`, a `terminal` block's, shows.
    pub(in super::super) fn place_of_block(&self, pane: PaneId) -> Option<&Place> {
        let mut given = self.windows.values().flat_map(|state| state.block_panes.given());
        given.find(|(_, shown, _)| *shown == pane).map(|(.., place)| place)
    }

    /// As [`Workspace::chosen_pane_in`], in the current window.
    pub(in super::super) fn chosen_pane(&self) -> Option<PaneId> {
        self.chosen_pane_in(self.layout.current())
    }

    /// The pane the person last chose in `window`, in a tab or a `terminal`
    /// block, on screen or not: that of the tab shown, unless they chose a
    /// block since; in a layout without tabs' panes, the first block's.
    pub fn chosen_pane_in(&self, window: WindowId) -> Option<PaneId> {
        let state = self.view_of(window)?;
        let in_tab = || self.layout.active_in(window).map(|tab| tab.stored_focus());
        let blocks = self.panes_in_blocks(state);
        if blocks.is_empty() {
            return in_tab();
        }
        let aside = self.layout.aside_in(window).filter(|aside| blocks.iter().any(|(_, pane)| pane == aside));
        if self.tree_in(state).has(Block::Panes) {
            aside.or_else(in_tab)
        } else {
            aside.or_else(|| blocks.first().map(|(_, pane)| *pane))
        }
    }

    /// Whether what the person last chose here is in a `terminal` block.
    pub(in super::super) fn chose_a_block(&self) -> bool {
        self.chosen_pane().is_some_and(|pane| self.window_of_block(pane).is_some())
    }

    /// Actions on a tab's splits must never act on a tab behind the block.
    pub(in super::super) fn require_tab_pane(&self, pane: PaneId) -> Result<(), Said> {
        if self.window_of_block(pane).is_some() {
            return Err(refusals::terminal_block().into());
        }
        Ok(())
    }

    /// Where each `terminal` block of the current window that has a pane a
    /// person could see draws it.
    pub(in super::super) fn block_rects(&self) -> Vec<(PaneId, Rect)> {
        if self.win().block_panes.0.is_empty() {
            return Vec::new();
        }
        if self.win().geometry.is_none() {
            return Vec::new();
        }
        let placement = self.placement();
        let seen = placement.views().blocks.iter().filter(|(_, view)| view.shows(view.area()));
        seen.map(|(pane, view)| (*pane, view.area())).collect()
    }

    /// `window`'s block that `shows` that shows `terminal` of `place` from now
    /// on, or nothing: its pane then.
    pub(in super::super) fn give_block(
        &mut self,
        window: WindowId,
        shows: &Shows,
        terminal: Option<(Place, TerminalId)>,
    ) -> Option<PaneId> {
        let before = self.view_of(window)?.block_panes.of(shows);
        let is_open = |(place, terminal): &(Place, TerminalId)| {
            before.is_some_and(|pane| self.panes.showing(&place.machine, terminal).any(|shown| shown == pane))
        };
        if terminal.as_ref().is_some_and(is_open) {
            return before;
        }
        let given = terminal.map(|(place, terminal)| {
            let pane = self.layout.new_pane_id();
            self.show_in(pane, &place, Some(&terminal));
            if let Some(shown) =
                self.panes.get_mut(&pane).filter(|p| matches!(p.status, crate::model::pane::Status::Starting))
            {
                shown.status = crate::model::pane::Status::Waiting(refusals::not_shown_yet().into());
            }
            BlockPane { shows: shows.clone(), pane, place }
        });
        let pane = given.as_ref().map(|given| given.pane);
        self.let_go_of_blocks(window, |given| given == shows);
        self.change_view(window, |state| state.block_panes.0.extend(given));
        self.layout_changed = true;
        pane
    }

    /// The panes `window` has of its blocks that show what `which` picks go,
    /// their terminals detached where nothing else shows them.
    pub(in super::super) fn let_go_of_blocks(&mut self, window: WindowId, which: impl Fn(&Shows) -> bool) {
        let mut gone = Vec::new();
        self.change_view(window, |state| {
            gone = state.block_panes.0.extract_if(.., |given| which(&given.shows)).collect();
        });
        let mut left = BTreeSet::new();
        for BlockPane { pane, place, .. } in gone {
            self.let_go_of(pane);
            left.insert(place);
        }
        self.leave_unshown(left);
    }

    /// What was chosen for blocks that the layout `window` shows no longer
    /// has is forgotten.
    pub(in super::super) fn forget_blocks_gone(&mut self, window: WindowId) {
        let Some(state) = self.view_of(window) else { return };
        let (showing, blocks) = (state.layout.showing().to_string(), state.terminal_blocks(&self.tree_in(state)));
        let has = |shows: &Shows| blocks.iter().any(|(_, has)| has == shows);
        self.let_go_of_blocks(window, |shows| {
            matches!(shows, Shows::Chosen { layout, .. } if names::same(layout, &showing)) && !has(shows)
        });
    }

    /// Each block's terminal is in the session its machine lists it in now.
    pub(in super::super) fn follow_block_places(&mut self) {
        let mut moved = Vec::new();
        for (window, state) in self.windows() {
            for (_, pane, place) in state.block_panes.given() {
                let Some(terminal) = self.panes.get(&pane).and_then(|shown| shown.terminal.as_ref()) else { continue };
                let listed = self.listed_terminal(&place.machine, terminal).map(|(session, _)| session);
                if let Some(session) = listed.filter(|session| *session != place.session) {
                    moved.push((window, pane, session));
                }
            }
        }
        for (window, pane, session) in moved {
            if let Some(shown) = self.panes.get_mut(&pane) {
                shown.session = Some(session.clone());
            }
            self.change_view(window, |state| {
                let given = state.block_panes.0.iter_mut().filter(|given| given.pane == pane);
                given.for_each(|given| given.place.session = session.clone());
            });
        }
    }

    /// The tab exemption belongs to the terminal, even when its first
    /// pane has gone. Count each attachment just once across all windows.
    fn block_attachments(&self) -> impl Iterator<Item = PaneId> + '_ {
        let tabs: BTreeSet<_> = self.strip.pane_keys.keys().filter_map(|id| self.panes.name_of(*id)).collect();
        self.panes.values().filter(move |p| p.attach_sent && !tabs.contains(&p.id)).map(|p| p.id)
    }

    pub(in super::super) fn too_many_in_blocks(&self, pane: PaneId) -> Option<Said> {
        self.window_of_block(pane)?;
        if self.strip.pane_keys.keys().any(|id| self.panes.are_one(*id, pane)) {
            return None;
        }
        (self.block_attachments().count() >= MOST_ATTACHED).then(limit_message)
    }

    /// Removing a last tab can make an existing attachment count against
    /// the limit. Keep the oldest screens attached and retry the rest on layout.
    pub(in super::super) fn limit_block_attachments(&mut self) {
        let excess: Vec<_> = self.block_attachments().skip(MOST_ATTACHED).collect();
        for pane in excess {
            if let Some(paste) = self.pasting.as_ref().filter(|paste| self.panes.are_one(paste.pane, pane)) {
                self.finish_paste_from(paste.pane);
            }
            let p = self.panes.get_mut(&pane).expect("attached terminal");
            p.attach_sent = false;
            p.status = Status::Waiting(limit_message());
            p.presence = Default::default();
            p.sent = None;
            self.effects.push(Effect::Detach { pane });
        }
    }
}

fn limit_message() -> Said {
    refusals::too_many_shown(Theirs::number(MOST_ATTACHED)).into()
}

#[cfg(test)]
mod tests;
