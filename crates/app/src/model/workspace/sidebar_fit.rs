//! How much of a window the sidebar takes (the owner, 2026-11-27): the
//! person's choice, the full sidebar at its width or the rail, held back
//! where the window is narrow so the panes keep room for a narrow settings
//! card, down to the sidebar's least, then the rail. Worked out from the
//! choice and the window each time it's asked, never stored, so the
//! choice `window-state.json` keeps is never written over: widening the window
//! brings the chosen width back.

use super::Workspace;
use super::arranging::sidebar_ask;
use super::windows::WindowState;
use crate::model::blocks::{Ask, Places, SIDEBAR};
pub use crate::model::blocks::{SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN};

/// The sidebar as a window shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShownSidebar {
    /// The full sidebar, this wide.
    Full(f32),
    /// The 44 px rail.
    Rail,
}

impl ShownSidebar {
    fn of(places: &Places) -> ShownSidebar {
        match places.get(SIDEBAR).filter(|place| !place.folded).and_then(|place| place.spot) {
            Some(spot) => ShownSidebar::Full(spot.slot.w),
            None => ShownSidebar::Rail,
        }
    }

    /// The full sidebar's width; none for the rail.
    pub fn width(self) -> Option<f32> {
        match self {
            ShownSidebar::Full(width) => Some(width),
            ShownSidebar::Rail => None,
        }
    }
}

impl Workspace {
    /// The sidebar the current window shows.
    pub fn sidebar_shown(&self) -> ShownSidebar {
        self.sidebar_shown_in(self.win())
    }

    /// The sidebar `window` shows: the chosen width while that leaves the
    /// panes their least, else what does, down to [`SIDEBAR_MIN`];
    /// narrower, the rail, or the least width while the person asked for
    /// the sidebar there.
    fn sidebar_shown_in(&self, window: &WindowState) -> ShownSidebar {
        ShownSidebar::of(&self.sidebar_with(window, sidebar_ask(window)))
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
        let chosen = Ask::Chosen(self.win().sidebar_width);
        if ShownSidebar::of(&self.sidebar_with(self.win(), chosen)) != ShownSidebar::Rail {
            self.win_mut().sidebar_asked_open = false;
        }
    }

    /// `state`'s word on a window's sidebar: what it shows, and the
    /// choice behind it.
    pub fn sidebar_json(&self, window: &WindowState) -> serde_json::Value {
        let shown = self.sidebar_shown_in(window);
        serde_json::json!({
            "visible": shown.width().is_some(),
            "width": shown.width(),
            "chosen": {"visible": window.sidebar_visible, "width": window.sidebar_width},
        })
    }
}

#[cfg(test)]
mod tests;
