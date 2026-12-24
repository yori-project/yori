//! How much of a window the sidebar takes (the owner, 2026-11-27): the
//! person's choice, the full sidebar at its width or the rail, held back
//! where the window is narrow so the panes keep room for a narrow settings
//! card, down to the sidebar's least, then the rail. Worked out from the
//! choice and the window each time it's asked, never stored, so the
//! choice `layout.json` keeps is never written over: widening the window
//! brings the chosen width back.

use super::super::settings_width::NARROW_PANE_LEAST;
use super::Workspace;
use super::windows::WindowState;

/// The sidebar's width range.
pub const SIDEBAR_MIN: f32 = 200.0;
/// See [`SIDEBAR_MIN`].
pub const SIDEBAR_MAX: f32 = 400.0;
/// The sidebar's width at first.
pub const SIDEBAR_DEFAULT: f32 = 260.0;

/// The sidebar as a window shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShownSidebar {
    /// The full sidebar, this wide.
    Full(f32),
    /// The 44 px rail.
    Rail,
}

impl ShownSidebar {
    /// The full sidebar's width; none for the rail.
    pub fn width(self) -> Option<f32> {
        match self {
            ShownSidebar::Full(width) => Some(width),
            ShownSidebar::Rail => None,
        }
    }
}

impl WindowState {
    /// The sidebar this window shows, its content area's margins taking
    /// `margins` of its width: the chosen width while that leaves the
    /// panes [`NARROW_PANE_LEAST`], else what does, down to
    /// [`SIDEBAR_MIN`]; narrower, the rail, or the least width while the
    /// person asked for the sidebar there.
    pub fn shown_sidebar(&self, margins: f32) -> ShownSidebar {
        if !self.sidebar_visible {
            return ShownSidebar::Rail;
        }
        let room = self.sidebar_room(margins);
        if room >= SIDEBAR_MIN {
            return ShownSidebar::Full(self.sidebar_width.min(room));
        }
        if self.sidebar_asked_open { ShownSidebar::Full(SIDEBAR_MIN) } else { ShownSidebar::Rail }
    }

    /// The most the sidebar may take and leave the panes their least.
    fn sidebar_room(&self, margins: f32) -> f32 {
        self.window.0 - margins - NARROW_PANE_LEAST
    }
}

impl Workspace {
    /// The sidebar the current window shows.
    pub fn sidebar_shown(&self) -> ShownSidebar {
        self.win().shown_sidebar(self.content_margins)
    }

    /// ⌘B: the full sidebar becomes the rail, and the rail
    /// the full sidebar.
    pub(super) fn toggle_sidebar(&mut self) {
        match self.sidebar_shown() {
            ShownSidebar::Full(_) => self.close_sidebar(),
            ShownSidebar::Rail => self.open_sidebar(),
        }
    }

    /// The person asked for the full sidebar (⌘B, a click on the rail,
    /// its edge dragged out of the rail): shown, at its least width where
    /// the window is too narrow for it, until it is closed or the window
    /// has room for it.
    pub fn open_sidebar(&mut self) {
        self.win_mut().sidebar_visible = true;
        if self.sidebar_shown() == ShownSidebar::Rail {
            self.win_mut().sidebar_asked_open = true;
        }
        self.layout_changed = true;
    }

    /// The person chose the rail (⌘B, the edge dragged below 160 px).
    pub fn close_sidebar(&mut self) {
        self.win_mut().sidebar_visible = false;
        self.win_mut().sidebar_asked_open = false;
        self.layout_changed = true;
    }

    /// The window was resized: once it has room for the sidebar, a
    /// sidebar asked for in a narrower one follows the rule again, so a
    /// later narrowing falls back to the rail.
    pub(super) fn sidebar_after_resize(&mut self) {
        let margins = self.content_margins;
        if self.win().sidebar_room(margins) >= SIDEBAR_MIN {
            self.win_mut().sidebar_asked_open = false;
        }
    }

    /// `state`'s word on a window's sidebar: what it shows, and the
    /// choice behind it.
    pub fn sidebar_json(&self, window: &WindowState) -> serde_json::Value {
        let shown = window.shown_sidebar(self.content_margins);
        serde_json::json!({
            "visible": shown.width().is_some(),
            "width": shown.width(),
            "chosen": {"visible": window.sidebar_visible, "width": window.sidebar_width},
        })
    }
}

#[cfg(test)]
mod tests;
