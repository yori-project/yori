//! What a window shows: where its blocks are, which panes are on screen and
//! which has the keyboard. It is worked out from what a person chose and
//! what is open ([`Given`]), none of which reads it back, so arranging the
//! window can't change what it is arranged from.

use super::blocks::{self, Asks, Block, Node, NodeId, Places};
use super::layout::PaneId;
use std::sync::{Arc, Mutex, PoisonError};

/// All that a window's placement is made from.
#[derive(Debug, Clone)]
pub struct Given {
    /// Its layout's tree.
    pub tree: Arc<Node>,
    /// Its size.
    pub size: (f32, f32),
    /// What each node asks for: the person's changes, what is open, and how
    /// long the contents are.
    pub asks: Asks,
    /// The panes its tab draws: all of the tab's, or the zoomed one.
    pub panes: Vec<PaneId>,
    /// The pane the person last chose.
    pub focus: Option<PaneId>,
}

impl PartialEq for Given {
    fn eq(&self, other: &Given) -> bool {
        // A tree narrowed to the window is made anew each time it is asked for.
        (Arc::ptr_eq(&self.tree, &other.tree) || self.tree == other.tree)
            && (self.size, self.focus) == (other.size, other.focus)
            && self.panes == other.panes
            && self.asks == other.asks
    }
}

/// A window as it is arranged.
#[derive(Debug)]
pub struct Placement {
    places: Arc<Places>,
    /// The node that draws the tab shown, while one does.
    draws_panes: Option<NodeId>,
    panes: Vec<PaneId>,
    focus: Option<PaneId>,
}

impl Placement {
    fn of(given: &Given) -> Placement {
        let places = blocks::arrange(&given.tree, given.size, &given.asks);
        let draws_panes = places.open(Block::Panes).next().map(|(place, _)| place.id.clone());
        Placement { places: Arc::new(places), draws_panes, panes: given.panes.clone(), focus: given.focus }
    }

    /// Where its blocks are.
    pub fn places(&self) -> Arc<Places> {
        self.places.clone()
    }

    /// Whether the tab shown is drawn.
    pub fn draws_panes(&self) -> bool {
        self.draws_panes.is_some()
    }

    /// The pane that has the keyboard: the one the person last chose, while
    /// it is on screen.
    pub fn keyboard(&self) -> Option<PaneId> {
        self.focus.filter(|pane| self.draws_panes() && self.panes.contains(pane))
    }

    /// `pane`, if it is on screen.
    pub fn shown(self: &Arc<Placement>, pane: PaneId) -> Option<ShownPane> {
        let node = self.draws_panes.clone().filter(|_| self.panes.contains(&pane))?;
        Some(ShownPane { pane, node, placement: self.clone() })
    }
}

/// A pane on screen, in the placement that says so: the only thing that can
/// be typed into. Made by [`Placement::shown`] alone, and asked for again
/// each time something is sent, so it is neither made elsewhere nor kept:
///
/// ```compile_fail
/// use yori_app::model::{blocks::NodeId, layout::PaneId, placement::{Placement, ShownPane}};
/// fn hidden(pane: PaneId, node: NodeId, placement: std::sync::Arc<Placement>) -> ShownPane {
///     ShownPane { pane, node, placement }
/// }
/// ```
///
/// ```compile_fail
/// fn kept(shown: &yori_app::model::placement::ShownPane) -> yori_app::model::placement::ShownPane {
///     shown.clone()
/// }
/// ```
#[derive(Debug)]
pub struct ShownPane {
    pane: PaneId,
    node: NodeId,
    placement: Arc<Placement>,
}

impl ShownPane {
    /// Which pane.
    pub fn pane(&self) -> PaneId {
        self.pane
    }

    /// Whether `now` is the same pane in the same node of the same placement.
    pub fn is_still(&self, now: &ShownPane) -> bool {
        (self.pane, &self.node) == (now.pane, &now.node) && Arc::ptr_eq(&self.placement, &now.placement)
    }
}

/// The last placement made for a window, for as long as it is given the same.
#[derive(Debug, Default)]
pub struct Kept(Mutex<Option<(Given, Arc<Placement>)>>);

impl Kept {
    /// The placement `given` makes.
    pub fn of(&self, given: Given) -> Arc<Placement> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((before, placement)) = &*kept
            && *before == given
        {
            return placement.clone();
        }
        let placement = Arc::new(Placement::of(&given));
        *kept = Some((given, placement.clone()));
        placement
    }
}
