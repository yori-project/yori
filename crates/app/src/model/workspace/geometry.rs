//! What the UI measures: where panes go and how big a cell is ([`Geometry`]),
//! and each pane's size taken from it.

use super::super::layout::{Node, PaneId, Rect};
use super::effect::Effect;
use super::{MIN_COLS, MIN_ROWS, Workspace};
use yori_client::Size;

/// Where panes go and how big a cell is, which the UI measures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    /// The area panes share in the tab shown.
    pub pane_area: Rect,
    /// Where the tab strip ends: the window's content's right edge, past
    /// any side panel, so what ends the strip never moves for one.
    pub strip_right: f32,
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
        if self.win().geometry == Some(geometry) {
            return;
        }
        self.win_mut().geometry = Some(geometry);
        // Wide again, the section list is back: its menu is gone.
        if !self.settings_narrow() {
            self.section_menu_left();
        }
        self.relayout();
        self.restore_if_ready();
    }

    /// Each pane's rectangle in the tab shown: the zoomed pane's alone,
    /// filling the tab, while one is.
    pub fn pane_rects(&self) -> Vec<(PaneId, Rect)> {
        if let Some(zoomed) = self.zoomed_rect() {
            return vec![zoomed];
        }
        match (self.layout.active(), self.win().geometry) {
            (Some(tab), Some(g)) => tab.root.rects(g.pane_area, g.gap),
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
        type Sizing = (super::super::layout::WindowId, Option<Geometry>, Option<(PaneId, Rect)>);
        let windows: Vec<Sizing> =
            self.windows()
                .map(|(w, v)| {
                    let zoomed = v.zoomed.zip(v.geometry).filter(|(z, _)| {
                        self.layout.active_in(w).is_some_and(|t| t.focus == *z && t.root.contains(*z))
                    });
                    (w, v.geometry, zoomed.map(|(z, g)| (z, g.pane_area)))
                })
                .collect();
        for (window, geometry, zoomed) in windows {
            let Some(g) = geometry else { continue };
            let tabs: Vec<Node> = self.layout.tabs_in(window).iter().map(|t| t.root.clone()).collect();
            for root in tabs {
                for (pane, rect) in root.rects(g.pane_area, g.gap) {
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

    /// Whether every pane of `root` would be at least the smallest size.
    pub(super) fn fits(&self, root: &Node) -> bool {
        self.fits_in(self.layout.current(), root)
    }

    pub(super) fn fits_in(&self, window: crate::model::layout::WindowId, root: &Node) -> bool {
        let Some(g) = self.view_of(window).and_then(|v| v.geometry) else { return true };
        root.rects(g.pane_area, g.gap).iter().all(|(_, r)| {
            let c = g.cells(*r);
            c.cols >= MIN_COLS && c.rows >= MIN_ROWS
        })
    }
}
