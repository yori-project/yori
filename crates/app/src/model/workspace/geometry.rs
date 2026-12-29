//! What the UI measures: where panes go and how big a cell is ([`Geometry`]),
//! and each pane's size taken from it.

use super::super::layout::{Node, PaneId, Rect, WindowId};
use super::effect::Effect;
use super::{MIN_COLS, MIN_ROWS, Workspace};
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

impl Geometry {
    /// Where the panes of `root` go: nowhere without a place for them.
    pub fn pane_rects(&self, root: &Node) -> Vec<(PaneId, Rect)> {
        self.pane_area.map(|area| root.rects(area, self.gap)).unwrap_or_default()
    }

    /// The rectangle a pane's terminal is drawn in.
    pub fn terminal_rect(&self, pane: Rect) -> Rect {
        pane.inset(
            self.border + self.bar + self.pad_y,
            self.border + self.pad_x,
            self.border + self.pad_y,
            self.border + self.pad_x,
        )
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
        if geometry.chat == Some(super::super::chat::panel::PanelPlace::NoRoom) {
            self.chat_without_room();
        }
        if geometry.shells == Some(super::super::shells::PanelPlace::NoRoom) {
            self.shells_without_room();
        }
        let before = self.win().geometry;
        if before == Some(geometry) {
            return;
        }
        self.win_mut().geometry = Some(geometry);
        // Wide again, the section list is back: its menu is gone.
        if !self.settings_narrow() {
            self.section_menu_left();
        }
        self.relayout();
        if before.is_some_and(|before| before.pane_area.is_none()) {
            self.attach_waiting_panes(None);
        }
        self.restore_if_ready();
        self.open_first_tab_if_due();
    }

    /// Each pane's rectangle in the tab shown: the zoomed pane's alone,
    /// filling the tab, while one is.
    pub fn pane_rects(&self) -> Vec<(PaneId, Rect)> {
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
    /// app sends each pane's latest size at most once a frame.
    pub(super) fn relayout(&mut self) {
        self.version += 1;
        // Each window's tabs at that window's size, its zoomed pane filling
        // its tab.
        type Sizing = (WindowId, Option<Geometry>, Option<(PaneId, Rect)>);
        let windows: Vec<Sizing> = self
            .windows()
            .map(|(w, v)| (w, v.geometry, v.zoomed.zip(v.geometry).and_then(|(z, g)| self.zoomed_in(w, z, &g))))
            .collect();
        for (window, geometry, zoomed) in windows {
            let Some(g) = geometry else { continue };
            let tabs: Vec<Node> = self.layout.tabs_in(window).iter().map(|t| t.root.clone()).collect();
            for root in tabs {
                for (pane, rect) in g.pane_rects(&root) {
                    let rect = match zoomed {
                        Some((z, area)) if z == pane => area,
                        _ => rect,
                    };
                    if let Some(p) = self.panes.get_mut(&pane)
                        && let Some(size) = p.set_cells(g.cells(rect))
                    {
                        self.effects.push(Effect::Resize { pane, size });
                    }
                }
            }
        }
        // A program that asked for in-band size reports (mode 2048) hears
        // the new size from the pane's screen.
        for pane in self.panes.keys().copied().collect::<Vec<_>>() {
            self.send_replies(pane);
        }
        self.relayout_viewers();
        self.sync_browser_sizes();
        self.note_used();
    }

    /// The pane `zoomed` in `window` and the area it fills, while it is the
    /// one focused there.
    fn zoomed_in(&self, window: WindowId, zoomed: PaneId, geometry: &Geometry) -> Option<(PaneId, Rect)> {
        let tab = self.layout.active_in(window)?;
        let fills = tab.stored_focus() == zoomed && tab.root.contains(zoomed);
        Some((zoomed, geometry.pane_area.filter(|_| fills)?))
    }

    /// Whether `pane`'s window has a place for its panes, or hasn't been
    /// measured yet. A terminal that has none isn't attached: an attachment
    /// carries a size, which one nobody drives takes.
    pub(super) fn has_a_place(&self, pane: PaneId) -> bool {
        let geometry = self.layout.window_of_pane(pane).and_then(|w| self.view_of(w)?.geometry);
        geometry.is_none_or(|g| g.pane_area.is_some())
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
