//! Tabs and their split layouts, and which pane has focus, as the window draws
//! them: the sessions' structures (`workspace/tabs.rs` keeps them in step),
//! with app-local ids.
//!
//! A tab's panes are a binary tree of splits: each split puts two parts
//! side by side (`Right`) or one above the other (`Down`), with a ratio for
//! the first part. Geometry is computed here, in window pixels, so the
//! reading order of panes, dividers and the smallest pane can be tested
//! without a window.

mod groups;
pub(crate) use groups::Groups;
mod node;
mod tabs;
mod window;

pub use node::{Divider, Node, Path};
use std::fmt;
pub use window::{MAX_WINDOWS, WindowId};

/// A pane, in this app (not stable across launches).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(pub u64);

/// A tab, in this app (not stable across launches).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub u64);

impl fmt::Display for PaneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "p{}", self.0)
    }
}

impl fmt::Display for TabId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "t{}", self.0)
    }
}

impl PaneId {
    /// `p3` back to the pane it names.
    pub fn parse(text: &str) -> Option<PaneId> {
        text.strip_prefix('p')?.parse().ok().map(PaneId)
    }
}

impl TabId {
    /// `t3` back to the tab it names.
    pub fn parse(text: &str) -> Option<TabId> {
        text.strip_prefix('t')?.parse().ok().map(TabId)
    }
}

/// Which way a split puts its two parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Side by side: the new pane to the right (⌘D).
    Right,
    /// One above the other: the new pane below (⌘⇧D).
    Down,
}

impl Axis {
    /// As `window-state.json` and `state` say it.
    pub fn as_str(self) -> &'static str {
        match self {
            Axis::Right => "right",
            Axis::Down => "down",
        }
    }
}

/// A rectangle in window pixels (logical).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Rect {
    /// A rectangle from its left, top, width and height.
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    /// Whether `(x, y)` is inside.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    /// The rectangle shrunk by `top`, `right`, `bottom` and `left`.
    pub fn inset(&self, top: f32, right: f32, bottom: f32, left: f32) -> Rect {
        Rect::new(self.x + left, self.y + top, (self.w - left - right).max(0.0), (self.h - top - bottom).max(0.0))
    }

    /// The part of it in `outer`: of no size where it is all outside.
    pub fn shared(&self, outer: Rect) -> Rect {
        let (x, y) = (self.x.max(outer.x), self.y.max(outer.y));
        let (right, bottom) = (self.right().min(outer.right()), self.bottom().min(outer.bottom()));
        Rect::new(x, y, (right - x).max(0.0), (bottom - y).max(0.0))
    }

    /// The right edge.
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    /// The bottom edge.
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

/// Panes in reading order: left to right, top to bottom.
/// Rows are told apart by their top edge, so a pane spanning two rows
/// comes before what's to its right on the lower row.
pub fn reading_order(rects: &[(PaneId, Rect)]) -> Vec<PaneId> {
    let mut sorted: Vec<&(PaneId, Rect)> = rects.iter().collect();
    sorted.sort_by(|(_, a), (_, b)| {
        (a.y.round() as i64, a.x.round() as i64).cmp(&(b.y.round() as i64, b.x.round() as i64))
    });
    sorted.into_iter().map(|(p, _)| *p).collect()
}

/// Where a pane dragged by its bar lands when let go over pane `rect` at
/// `(x, y)`: the middle half each way
/// swaps the two, nearer an edge it goes beside it on that side.
pub fn drop_side(rect: Rect, x: f32, y: f32) -> super::structure::Side {
    use super::structure::Side;
    let u = ((x - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
    let v = ((y - rect.y) / rect.h.max(1.0)).clamp(0.0, 1.0);
    if (0.25..=0.75).contains(&u) && (0.25..=0.75).contains(&v) {
        return Side::Swap;
    }
    let edges = [(u, Side::Left), (1.0 - u, Side::Right), (v, Side::Up), (1.0 - v, Side::Down)];
    edges.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, s)| s).unwrap_or(Side::Swap)
}

/// What of pane `rect` a pane dropped on `side` of it takes, drawn while
/// dragging: the half on that side, or all of it for a swap.
pub fn drop_area(rect: Rect, side: super::structure::Side) -> Rect {
    use super::structure::Side;
    let (hw, hh) = (rect.w / 2.0, rect.h / 2.0);
    match side {
        Side::Left => Rect::new(rect.x, rect.y, hw, rect.h),
        Side::Right => Rect::new(rect.x + hw, rect.y, rect.w - hw, rect.h),
        Side::Up => Rect::new(rect.x, rect.y, rect.w, hh),
        Side::Down => Rect::new(rect.x, rect.y + hh, rect.w, rect.h - hh),
        Side::Swap => rect,
    }
}

/// One tab: its panes and which of them has focus.
#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    /// Which tab.
    pub id: TabId,
    /// Its panes.
    pub root: Node,
    /// The pane with focus; always one of `root`'s.
    focus: PaneId,
}

impl Tab {
    /// A tab of `root`, with focus on `focus`, one of its panes.
    pub fn new(id: TabId, root: Node, focus: PaneId) -> Tab {
        Tab { id, root, focus }
    }

    /// Give `pane`, one of its own, the focus.
    pub fn focus_on(&mut self, pane: PaneId) {
        self.focus = pane;
    }

    /// The pane with focus, on screen or not
    /// ([`Layout::stored_focus`]).
    pub fn stored_focus(&self) -> PaneId {
        self.focus
    }
}

/// Every tab of every window, in strip order; which window holds each, and
/// which tab each window shows. Everything that says
/// "the tab shown", "the focused pane" or "the strip" means the current
/// window's: the one the app is acting in ([`Layout::current`]).
#[derive(Debug, Clone)]
pub struct Layout {
    tabs: Vec<Tab>,
    next: u64,
    /// Which window holds each tab: each open tab is in exactly one.
    window_of: std::collections::HashMap<TabId, WindowId>,
    /// The tab each window shows.
    active: std::collections::HashMap<WindowId, TabId>,
    pub(crate) groups: std::collections::HashMap<WindowId, Groups>,
    /// The open windows, in the order they were opened.
    windows: Vec<WindowId>,
    /// The window the app acts in now.
    current: WindowId,
    /// The pane in none of its tabs that the person last chose in a window,
    /// while they have chosen no tab or pane of one since.
    aside: std::collections::HashMap<WindowId, PaneId>,
    /// The windows by when they last had the focus, the latest first.
    recent: Vec<WindowId>,
    /// The last window's number.
    last_window: u32,
    /// A window other than the current one that a tab was shown or a pane
    /// focused in: the app brings it forward.
    wanted: Option<WindowId>,
}

impl Default for Layout {
    fn default() -> Layout {
        Layout::new()
    }
}

impl Layout {
    /// No tabs, one window.
    pub fn new() -> Layout {
        Layout {
            tabs: Vec::new(),
            next: 1,
            window_of: Default::default(),
            active: Default::default(),
            groups: Default::default(),
            aside: Default::default(),
            windows: vec![WindowId::FIRST],
            current: WindowId::FIRST,
            recent: vec![WindowId::FIRST],
            last_window: 1,
            wanted: None,
        }
    }

    /// A new pane id, never given before by this layout.
    pub fn new_pane_id(&mut self) -> PaneId {
        self.next += 1;
        PaneId(self.next)
    }

    /// A new tab id, never given before by this layout, in the current
    /// window: a tab made here opens in the window it was asked from.
    pub fn new_tab_id(&mut self) -> TabId {
        let id = self.unplaced_tab_id();
        self.window_of.insert(id, self.current);
        id
    }

    /// A new tab id in no window yet: a tab from elsewhere, placed by
    /// [`Layout::replace`], unless [`Layout::place`] says where first.
    pub fn unplaced_tab_id(&mut self) -> TabId {
        self.next += 1;
        TabId(self.next)
    }

    /// Put tab `tab` in window `window` (an open one).
    pub fn place(&mut self, tab: TabId, window: WindowId) {
        if self.windows.contains(&window) {
            self.window_of.insert(tab, window);
        }
    }
}

#[cfg(test)]
mod tests;
