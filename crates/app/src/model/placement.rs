//! What a window shows: where its blocks are, which panes are on screen and
//! which has the keyboard. It is worked out from what a person chose and
//! what is open ([`Given`]), none of which reads it back, so arranging the
//! window can't change what it is arranged from.

mod in_view;
mod opening;

pub use in_view::{PaneInsides, PanesView, Views};

use super::blocks::{self, Asks, Node, NodeId, Places};
use super::layout::{self, PaneId, Rect};
use std::sync::{Arc, Mutex, PoisonError};

/// A tab drawn in another group of panes.
#[derive(Debug, Clone, PartialEq)]
pub struct TabView {
    pub(crate) node: NodeId,
    pub(crate) id: layout::TabId,
    pub(crate) root: layout::Node,
    pub(crate) zoomed: Option<PaneId>,
}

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
    /// What a pane has round its cells there.
    pub insides: PaneInsides,
    /// The panes of the tab it shows.
    pub tab: Option<layout::Node>,
    pub(crate) active_node: Option<NodeId>,
    pub(crate) others: Vec<TabView>,
    /// The one of them that fills the tab, and is drawn alone.
    pub zoomed: Option<PaneId>,
    /// The pane of each `terminal` block of the tree that has one.
    pub in_blocks: Vec<(NodeId, PaneId)>,
    /// The pane the person last chose.
    pub focus: Option<PaneId>,
}

impl PartialEq for Given {
    fn eq(&self, other: &Given) -> bool {
        // A tree narrowed to the window is made anew each time it is asked for.
        (Arc::ptr_eq(&self.tree, &other.tree) || self.tree == other.tree)
            && (self.size, self.zoomed, self.focus) == (other.size, other.zoomed, other.focus)
            && self.insides == other.insides
            && self.tab == other.tab
            && self.active_node == other.active_node
            && self.others == other.others
            && self.in_blocks == other.in_blocks
            && self.asks == other.asks
    }
}

/// A window as it is arranged.
#[derive(Debug)]
pub struct Placement {
    places: Arc<Places>,
    /// Where panes are drawn.
    views: Views,
    /// The panes a person can see, those behind a zoomed one too.
    in_view: Vec<PaneId>,
    primary_count: usize,
    insides: PaneInsides,
    zoomed: Option<PaneId>,
    focus: Option<PaneId>,
}

impl Placement {
    fn of(given: &Given) -> Placement {
        let places = blocks::arrange(&given.tree, given.size, &given.asks);
        let views = Views::of(&places, given);
        let in_tab = views.tab.as_ref().zip(given.tab.as_ref()).map(|(view, tab)| {
            let mut rects = tab.rects(view.area, given.insides.gap);
            rects.iter_mut().filter(|(pane, _)| given.zoomed == Some(*pane)).for_each(|(_, rect)| *rect = view.area);
            rects.into_iter().filter(|(_, rect)| view.shows(*rect, &given.insides)).map(|(pane, _)| pane)
        });
        let in_blocks = views.blocks.iter().filter(|(_, view)| view.shows(view.area, &given.insides));
        let mut in_view: Vec<_> = in_tab.into_iter().flatten().chain(in_blocks.map(|(pane, _)| *pane)).collect();
        let primary_count = in_view.len();
        for (tab, view) in &views.others {
            for (pane, rect) in tab.root.rects(view.area, given.insides.gap) {
                let rect = if tab.zoomed == Some(pane) { view.area } else { rect };
                if view.shows(rect, &given.insides) {
                    in_view.push(pane);
                }
            }
        }
        Placement {
            places: Arc::new(places),
            views,
            in_view,
            primary_count,
            insides: given.insides,
            zoomed: given.zoomed,
            focus: given.focus,
        }
    }

    /// Where its blocks are.
    pub fn places(&self) -> Arc<Places> {
        self.places.clone()
    }

    /// Where panes are drawn, though none may be in view.
    pub fn views(&self) -> &Views {
        &self.views
    }

    /// Where its tab's panes go, while a person could see one that fills it.
    pub fn pane_area(&self, insides: &PaneInsides) -> Option<Rect> {
        self.views.tab.as_ref().filter(|view| view.shows(view.area, insides)).map(|view| view.area)
    }

    /// The panes that a person can see, but for a zoomed one over them.
    pub fn in_view(&self) -> &[PaneId] {
        &self.in_view
    }

    /// The part of its panes that is in the window, while a person could see
    /// one that fills them.
    pub fn panes_in_view(&self, insides: &PaneInsides) -> Option<Rect> {
        Some(self.pane_area(insides)?.shared(self.views.tab.as_ref()?.within))
    }

    /// The part of `rect`, which `pane` draws in, that is in the window: none
    /// unless a person can see the pane.
    pub fn part_in_view(&self, pane: PaneId, rect: Rect) -> Option<Rect> {
        let view = self.drawing(pane)?;
        Some(rect.shared(view.within))
    }

    /// The pane that has the keyboard: the one the person last chose, while
    /// it is on screen.
    pub fn keyboard(&self) -> Option<PaneId> {
        self.focus.filter(|pane| self.primary_shows(*pane))
    }

    /// The block with the keyboard, including when two show the same tab.
    pub(crate) fn keyboard_node(&self) -> Option<&NodeId> {
        Some(self.views.that_draws(self.keyboard()?)?.node())
    }

    /// `pane`, if it is on screen.
    pub fn shown(self: &Arc<Placement>, pane: PaneId) -> Option<ShownPane> {
        let node = self.drawing(pane)?.node.clone();
        Some(ShownPane { pane, node, placement: self.clone() })
    }

    fn drawing(&self, pane: PaneId) -> Option<&PanesView> {
        if self.primary_shows(pane) {
            return self.views.that_draws(pane);
        }
        self.views.others.iter().find_map(|(tab, view)| {
            let rect = match tab.zoomed {
                Some(p) if p == pane => view.area,
                Some(_) => return None,
                None => tab.root.rects(view.area, self.insides.gap).into_iter().find(|(p, _)| *p == pane)?.1,
            };
            view.shows(rect, &self.insides).then_some(view)
        })
    }

    fn primary_shows(&self, pane: PaneId) -> bool {
        let is_over = |zoomed| zoomed != pane && !self.views.blocks.iter().any(|(shown, _)| *shown == pane);
        self.in_view[..self.primary_count].contains(&pane) && !self.zoomed.is_some_and(is_over)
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
