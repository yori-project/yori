//! The app's windows on this device: opening, closing and renaming them,
//! which one the app acts in, and which window holds each tab.

use super::{Layout, PaneId, Tab, TabId};
use std::fmt;

/// One of the app's windows on this device: `w1`, `w2`…,
/// made by the app and kept in `window-state.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(pub u32);

impl fmt::Display for WindowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "w{}", self.0)
    }
}

impl WindowId {
    /// The first window.
    pub const FIRST: WindowId = WindowId(1);

    /// `w2` back to the window it names.
    pub fn parse(text: &str) -> Option<WindowId> {
        text.strip_prefix('w')?.parse().ok().filter(|n| *n > 0).map(WindowId)
    }
}

/// The most windows the app holds ("8 windows").
pub const MAX_WINDOWS: usize = 8;
impl Layout {
    /// The open windows, in the order they were opened.
    pub fn windows(&self) -> &[WindowId] {
        &self.windows
    }

    /// The window the app acts in now.
    pub fn current(&self) -> WindowId {
        self.current
    }

    /// Act in window `window` from now on (an open one).
    pub fn set_current(&mut self, window: WindowId) -> bool {
        let open = self.windows.contains(&window);
        if open {
            self.current = window;
        }
        open
    }

    /// Window `window` has the focus: the latest of [`Layout::recent`].
    pub fn touch(&mut self, window: WindowId) {
        if self.windows.contains(&window) {
            self.recent.retain(|w| *w != window);
            self.recent.insert(0, window);
        }
    }

    /// The windows by when they last had the focus, the latest first.
    pub fn recent(&self) -> &[WindowId] {
        &self.recent
    }

    /// A new window, with no tab yet, or `None` past [`MAX_WINDOWS`].
    pub fn new_window(&mut self) -> Option<WindowId> {
        if self.windows.len() >= MAX_WINDOWS {
            return None;
        }
        self.last_window += 1;
        let id = WindowId(self.last_window);
        self.windows.push(id);
        self.recent.push(id);
        Some(id)
    }

    /// A window `id` from `window-state.json`, as it was (or `false` past the bound).
    pub fn open_window(&mut self, id: WindowId) -> bool {
        if self.windows.contains(&id) {
            return true;
        }
        if self.windows.len() >= MAX_WINDOWS {
            return false;
        }
        self.last_window = self.last_window.max(id.0);
        self.windows.push(id);
        self.recent.push(id);
        true
    }

    /// Window `from`, holding no tab yet, is `to` from now on (the first
    /// launch's window becoming the first one `window-state.json` kept).
    pub fn rename_window(&mut self, from: WindowId, to: WindowId) {
        if from == to || self.windows.contains(&to) || self.window_of.values().any(|w| *w == from) {
            return;
        }
        for w in self.windows.iter_mut().chain(self.recent.iter_mut()) {
            if *w == from {
                *w = to;
            }
        }
        if let Some(t) = self.active.remove(&from) {
            self.active.insert(to, t);
        }
        if self.current == from {
            self.current = to;
        }
        self.last_window = self.last_window.max(to.0);
    }

    /// Forget window `window` (not the last one): its tabs, if any are left,
    /// go to the window focused last. The current window becomes that one
    /// if it was this.
    pub fn close_window(&mut self, window: WindowId) -> bool {
        if self.windows.len() < 2 || !self.windows.contains(&window) {
            return false;
        }
        self.windows.retain(|w| *w != window);
        self.recent.retain(|w| *w != window);
        self.active.remove(&window);
        self.groups.remove(&window);
        self.aside.remove(&window);
        let to = self.recent.first().copied().unwrap_or(self.windows[0]);
        for w in self.window_of.values_mut() {
            if *w == window {
                *w = to;
            }
        }
        if self.current == window {
            self.current = to;
        }
        true
    }

    /// The window holding tab `tab`.
    pub fn window_of(&self, tab: TabId) -> Option<WindowId> {
        self.window_of.get(&tab).copied()
    }

    /// The window holding `pane`'s tab.
    pub fn window_of_pane(&self, pane: PaneId) -> Option<WindowId> {
        self.tab_of(pane).and_then(|t| self.window_of(t.id))
    }

    /// Move tab `tab` to window `to`, shown there; the window it left shows
    /// the tab beside it. Whether it moved.
    pub fn move_to_window(&mut self, tab: TabId, to: WindowId) -> bool {
        let Some(from) = self.window_of(tab) else { return false };
        if from == to || !self.windows.contains(&to) {
            return false;
        }
        let was = self.index_in(from, tab);
        self.window_of.insert(tab, to);
        if self.active.get(&from) == Some(&tab) {
            self.active.remove(&from);
            let left = self.tabs_in(from);
            if let Some(t) = was.and_then(|i| left.get(i.min(left.len().saturating_sub(1)))).map(|t| t.id) {
                self.active.insert(from, t);
            }
        }
        self.choose_group(to, tab);
        self.active.insert(to, tab);
        self.forget_absent_tabs();
        true
    }

    /// Window `window`'s tabs, in strip order.
    pub fn tabs_in(&self, window: WindowId) -> Vec<&Tab> {
        self.tabs.iter().filter(|t| self.window_of.get(&t.id) == Some(&window)).collect()
    }

    /// The current window's tabs, in strip order.
    pub fn window_tabs(&self) -> Vec<&Tab> {
        self.tabs_in(self.current)
    }

    /// Windows holding no tab.
    pub fn empty_windows(&self) -> Vec<WindowId> {
        self.windows.iter().copied().filter(|w| !self.window_of.values().any(|v| v == w)).collect()
    }

    /// The tab window `window` shows.
    pub fn active_in(&self, window: WindowId) -> Option<&Tab> {
        let id = self.active.get(&window)?;
        self.tabs.iter().find(|t| t.id == *id)
    }

    pub(super) fn index_in(&self, window: WindowId, tab: TabId) -> Option<usize> {
        self.tabs_in(window).iter().position(|t| t.id == tab)
    }
}
