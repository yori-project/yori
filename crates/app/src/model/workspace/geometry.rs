//! What the UI measures: where panes go and how big a cell is ([`Geometry`]),
//! and each pane's size taken from it.

use super::super::layout::{Node, PaneId, Rect, WindowId};
use super::effect::Effect;
use super::windows::WindowState;
use super::{MIN_COLS, MIN_ROWS, Workspace};
use crate::model::blocks::{NodeId, Sides};
use crate::model::pane::SeenPane;
use crate::model::placement::{PaneInsides, Views};
use yori_client::Size;

/// Where panes go and how big a cell is, which the UI measures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    /// The area panes share in the tab shown; none where the window has no
    /// place for them now, and then no pane is sized by it.
    pub pane_area: Option<Rect>,
    /// A terminal cell's width.
    pub cell_w: f32,
    /// A terminal cell's height.
    pub cell_h: f32,
    /// The space between panes.
    pub gap: f32,
    /// A pane's border.
    pub border: f32,
    /// The pane bar's height, its bottom line included.
    pub bar: f32,
    /// The unmodified height for other nodes when the active group has no bar.
    pub theme_bar: f32,
    /// Terminal padding, top and bottom.
    pub pad_y: f32,
    /// Terminal padding, left and right.
    pub pad_x: f32,
    /// Where the chat panel shown went, or that the
    /// window has no room for it: none while no panel shows.
    pub chat: Option<super::super::chat::panel::PanelPlace>,
    /// Where the helper shells side panel went, or that there is no room.
    pub shells: Option<super::super::shells::PanelPlace>,
}

mod groups;

/// The view that measured a resize, before attachment normalization.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeSource {
    window: WindowId,
    view: PaneId,
    revision: u64,
    layout: u64,
}

pub(super) struct SizedView {
    pub window: WindowId,
    pub node: NodeId,
    pub pane: PaneId,
    pub rect: Rect,
    pub geometry: Geometry,
}

impl SizedView {
    fn cells(&self) -> Size {
        self.geometry.cells(self.rect)
    }
}

/// What a window's panes are sized by.
struct Sizing {
    window: WindowId,
    geometry: Geometry,
    views: Views,
    /// The pane that fills its tab, and where that is.
    zoomed: Option<(PaneId, Rect)>,
}

impl Geometry {
    pub(super) fn node_insides(self, state: &WindowState) -> std::collections::HashMap<NodeId, PaneInsides> {
        let measured = state.node_sizes.iter().flat_map(|nodes| nodes.keys());
        let plain = state
            .tree
            .iter()
            .filter(|_| self.bar != self.theme_bar && state.node_sizes.is_none())
            .flat_map(|tree| tree.walk())
            .map(|node| &node.id);
        let barless = state.layout.shown.iter().flat_map(|layout| &layout.barless);
        measured.chain(plain).chain(barless).map(|id| (id.clone(), self.at_node(state, id).insides())).collect()
    }

    pub(crate) fn at_node(self, state: &WindowState, node: &crate::model::blocks::NodeId) -> Self {
        let barless = state.layout.shown.as_ref().is_some_and(|layout| layout.barless.contains(node));
        let Some(crate::model::blocks::NodeMeasure { pane, font, .. }) =
            state.node_sizes.as_ref().and_then(|s| s.get(node))
        else {
            return Self { bar: if barless { 0. } else { self.theme_bar }, ..self };
        };
        let (cell_w, cell_h) = font.map_or((self.cell_w, self.cell_h), |s| s.cell);
        Self {
            cell_w,
            cell_h,
            gap: pane.gap,
            bar: if barless { 0. } else { pane.bar_height + 1. },
            pad_x: pane.padding_x,
            pad_y: pane.padding_y,
            ..self
        }
    }

    /// Where the panes of `root` go: nowhere without a place for them.
    pub fn pane_rects(&self, root: &Node) -> Vec<(PaneId, Rect)> {
        self.pane_area.map(|area| root.rects(area, self.gap)).unwrap_or_default()
    }

    /// The rectangle a pane's terminal is drawn in.
    pub fn terminal_rect(&self, pane: Rect) -> Rect {
        self.insides().cells_of(pane)
    }

    /// What each pane has round its cells.
    pub fn insides(&self) -> PaneInsides {
        let (side, end) = (self.border + self.pad_x, self.border + self.pad_y);
        let around = Sides { left: side, top: end + self.bar, right: side, bottom: end };
        PaneInsides { around, cell: (self.cell_w, self.cell_h), gap: self.gap }
    }

    pub(crate) fn viewer_rows(self, inner: Rect) -> usize {
        ((inner.h / self.cell_h.max(1.)).floor() as usize).max(1)
    }

    /// How many cells fit in a pane of `rect`.
    pub fn cells(&self, rect: Rect) -> Size {
        let inner = self.terminal_rect(rect);
        let cols = (inner.w / self.cell_w.max(1.0)).floor().clamp(1.0, 1000.0) as u16;
        let rows = (inner.h / self.cell_h.max(1.0)).floor().clamp(1.0, 500.0) as u16;
        Size::new(cols, rows)
    }
}

impl Workspace {
    /// The UI measured the window: panes take their sizes from it.
    pub fn set_geometry(&mut self, geometry: Geometry) {
        if self.win().layout.awaiting_fonts {
            return;
        }
        self.sync_file_lists();
        if geometry.chat == Some(super::super::chat::panel::PanelPlace::NoRoom) {
            self.chat_without_room();
        }
        if geometry.shells == Some(super::super::shells::PanelPlace::NoRoom) {
            self.shells_without_room();
        }
        let before = self.win().geometry;
        self.win_mut().geometry = Some(geometry);
        let views = self.placement().views().clone();
        let same_views = self.win().sized_in.as_ref() == Some(&views);
        if before == Some(geometry) && same_views {
            return;
        }
        self.win_mut().sized_in = Some(views);
        // Wide again, the section list is back: its menu is gone.
        if !self.settings_narrow() {
            self.section_menu_left();
        }
        self.relayout();
        self.restore_if_ready();
        self.open_first_tab_if_due();
    }

    /// Each pane's rectangle in the window: the tab shown's, and those of the
    /// `terminal` blocks, one drawn over another before it.
    pub fn pane_rects(&self) -> Vec<(PaneId, Rect)> {
        if !self.several_groups() && self.win().block_panes.given().next().is_none() {
            return self.tab_pane_rects();
        }
        self.pane_copies().into_iter().map(|(id, rect, _)| (id, rect)).collect()
    }

    /// Each pane's rectangle in the tab shown: the zoomed pane's alone,
    /// filling the tab, while one is.
    pub fn tab_pane_rects(&self) -> Vec<(PaneId, Rect)> {
        if self.several_groups() {
            let placement = self.placement();
            return placement.views().tab.iter().flat_map(|v| self.rects_in_group(v)).collect();
        }
        if let Some(zoomed) = self.zoomed_rect() {
            return vec![zoomed];
        }
        match (self.layout.active(), self.win().geometry) {
            (Some(tab), Some(g)) => g.pane_rects(&tab.root),
            _ => Vec::new(),
        }
    }

    /// Size every pane of every tab from the geometry; a driving pane
    /// whose size changed tells the daemon. Effects stay in order; the
    /// app sends each pane's latest size at most once a frame. One nobody
    /// could see, were its tab shown, keeps the size it has, and one that
    /// waited for a place it has now attaches.
    pub(super) fn relayout(&mut self) {
        self.version += 1;
        self.prepare_groups(self.layout.current());
        let owners = self.sizing_owners();
        self.sync_screens(&owners);
        for owner in &owners {
            let picked = &self.windows[&owner.window].layout;
            if picked.awaiting_fonts {
                continue;
            }
            if let Some(p) = self.panes.get_mut(&owner.pane)
                && let Some(size) = p.set_cells(owner.cells())
            {
                p.counts.resize_revision += 1;
                let source = ResizeSource {
                    window: owner.window,
                    view: owner.pane,
                    revision: p.counts.resize_revision,
                    layout: picked.presentation,
                };
                self.effects.push(Effect::Resize { pane: owner.pane, size, source });
            }
        }
        // A program that asked for in-band size reports (mode 2048) hears
        // the new size from the pane's screen.
        for pane in self.panes.values().map(|p| p.id).collect::<Vec<_>>() {
            self.send_replies(pane);
        }
        self.attach_waiting_panes(None);
        self.relayout_viewers(&owners);
        self.sync_browser_sizes();
        self.note_used();
    }

    /// A redraw can overtake delivery of model effects. Check the newest
    /// measurement and the current driver at the last possible moment.
    pub(crate) fn current_resize(&mut self, pane: PaneId, size: Size, source: ResizeSource) -> bool {
        self.size_where_used();
        let Some(p) = self.panes.get(&source.view) else { return false };
        if p.id != pane || !p.attach_sent || !p.is_driving() || !p.status.takes_keys() {
            return false;
        }
        if p.counts.resize_revision != source.revision || p.cells != size {
            return false;
        }
        if self.owns_measurement(source) {
            return true;
        }
        // This was the newest request, but it never reached the wire.
        // The next owner may measure exactly the same number of cells.
        self.panes.get_mut(&source.view).unwrap().sent = None;
        self.relayout();
        false
    }

    fn owns_measurement(&self, source: ResizeSource) -> bool {
        let Some(view) = self.view_of(source.window) else { return false };
        if view.layout.awaiting_fonts || view.layout.presentation != source.layout {
            return false;
        }
        self.sizing_owners().iter().any(|v| v.window == source.window && v.pane == source.view)
    }

    /// One eligible place per attachment, including its node's measurements.
    pub(super) fn sizing_owners(&self) -> Vec<SizedView> {
        let eligible: Vec<_> = self.sizings().iter().flat_map(|s| self.sized_in(s)).collect();
        if !self.panes.any_in_several() {
            return eligible;
        }
        let placed: Vec<_> = eligible.iter().map(|v| v.pane).collect();
        eligible
            .into_iter()
            .filter(|v| !self.panes.contains_key(&v.pane) || self.panes.sizes(v.pane, placed.iter().copied()))
            .collect()
    }

    fn sized_in(&self, sizing: &Sizing) -> Vec<SizedView> {
        let mut sizes: Vec<_> =
            self.layout.tabs_in(sizing.window).into_iter().flat_map(|tab| self.group_sizes(sizing, tab)).collect();
        sizes.extend(
            sizing.views.blocks.iter().filter_map(|(pane, view)| self.sized_view(sizing, view, *pane, view.area())),
        );
        sizes
    }

    fn sized_view(
        &self,
        sizing: &Sizing,
        view: &crate::model::placement::PanesView,
        pane: PaneId,
        rect: Rect,
    ) -> Option<SizedView> {
        let window = sizing.window;
        let geometry = sizing.geometry.at_node(&self.windows[&window], view.node());
        view.shows(rect).then(|| SizedView { window, node: view.node().clone(), pane, rect, geometry })
    }

    /// The terminal of the pane with the keyboard, in the window used last,
    /// has that pane's size from now on.
    pub(super) fn size_where_used(&mut self) {
        if !self.panes.any_in_several() {
            return;
        }
        let used = self.placement_of(self.front_window()).and_then(|placement| placement.keyboard());
        if used.is_some_and(|pane| self.panes.use_in(pane)) {
            self.relayout();
        }
    }

    /// The terminal `pane` shows, with the cells it has there.
    pub fn seen_pane(&self, pane: PaneId) -> Option<SeenPane<'_>> {
        let shown = self.panes.get(&pane)?;
        let here = || {
            let (rect, g) = self.pane_at(pane, None)?;
            Some(g.cells(rect))
        };
        let cells = if self.panes.any_in_several() { here() } else { None };
        Some(shown.seen_in(pane, cells.unwrap_or(shown.cells)))
    }

    /// What each window that is measured sizes its panes by.
    fn sizings(&self) -> Vec<Sizing> {
        let sizing = |(window, state): (WindowId, &WindowState)| {
            let geometry = state.geometry?;
            let views = self.placement_of(window)?.views().clone();
            let zoomed = self.zoomed_in(window, &geometry);
            Some(Sizing { window, geometry, views, zoomed })
        };
        self.windows().filter_map(sizing).collect()
    }

    /// The pane zoomed in `window` and the area it fills, while it is the one
    /// focused there.
    fn zoomed_in(&self, window: WindowId, geometry: &Geometry) -> Option<(PaneId, Rect)> {
        Some((self.group_zoom(window)?, geometry.pane_area?))
    }

    /// Whether a person could see `pane`, were its tab shown, or its window
    /// hasn't been measured yet: not before it is in a tab. A terminal nobody
    /// could see isn't attached: an attachment carries a size, which one
    /// nobody drives takes.
    pub(super) fn has_a_place(&self, pane: PaneId) -> bool {
        let window = self.window_of_block(pane).or_else(|| self.layout.window_of_pane(pane));
        if window.and_then(|id| self.view_of(id)).is_some_and(|v| v.layout.awaiting_fonts) {
            return false;
        }
        if let Some(window) = self.window_of_block(pane) {
            return self.has_a_place_in_a_block(pane, window);
        }
        let Some(window) = self.layout.window_of_pane(pane) else { return false };
        let Some(geometry) = self.view_of(window).and_then(|view| view.geometry) else { return true };
        if self.layout.groups.contains_key(&window) {
            return self
                .sizings()
                .iter()
                .find(|s| s.window == window)
                .zip(self.layout.tab_of(pane))
                .is_some_and(|(s, t)| self.group_sizes(s, t).iter().any(|v| v.pane == pane));
        }
        let zoomed = self.zoomed_in(window, &geometry).filter(|(id, _)| *id == pane);
        let split = || {
            let rects = geometry.pane_rects(&self.layout.tab_of(pane)?.root);
            rects.into_iter().find(|(id, _)| *id == pane)
        };
        let Some((_, rect)) = zoomed.or_else(split) else { return false };
        let placement = self.placement_of(window);
        let view = placement.as_ref().and_then(|placement| placement.views().tab.as_ref());
        view.is_some_and(|view| view.shows(rect))
    }

    /// As [`Workspace::has_a_place`], for a pane of one of `window`'s
    /// `terminal` blocks.
    fn has_a_place_in_a_block(&self, pane: PaneId, window: WindowId) -> bool {
        let Some(state) = self.view_of(window) else { return false };
        if state.geometry.is_none() {
            return self.panes_in_blocks(state).iter().any(|(_, shown)| *shown == pane);
        };
        let placement = self.placement_of(window);
        let mut blocks = placement.iter().flat_map(|placement| &placement.views().blocks);
        blocks.any(|(shown, view)| *shown == pane && view.shows(view.area()))
    }

    /// Whether every pane of `root` would be at least the smallest size.
    pub(super) fn fits(&self, root: &Node) -> bool {
        self.fits_in(self.layout.current(), root)
    }

    pub(super) fn fits_in(&self, window: crate::model::layout::WindowId, root: &Node) -> bool {
        let Some(g) = self.view_of(window).and_then(|v| v.geometry) else { return true };
        g.pane_rects(root).iter().all(|(_, r)| {
            let c = g.cells(*r);
            c.cols >= MIN_COLS && c.rows >= MIN_ROWS
        })
    }
}
