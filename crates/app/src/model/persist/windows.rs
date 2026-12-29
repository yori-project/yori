//! Which saved windows hold a tab that comes back.

use super::{Saved, SavedLayoutChange, SavedPanes, SavedTabRef, SavedTerminal, SavedTurn};
use serde::{Deserialize, Serialize};
use yori_proto::keeping::{OrUnknown, OtherKeys};

/// One of the app's windows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedAppWindow {
    /// Its id, `w1`…
    pub id: String,
    /// Logical width.
    pub width: f32,
    /// Logical height.
    pub height: f32,
    /// Its place on screen, where the platform says (not on Wayland).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    /// See `x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i32>,
    /// Whether it was full screen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub full_screen: bool,
    /// Its sidebar's width.
    pub sidebar_width: f32,
    /// Whether its sidebar shows in full (else the rail).
    pub sidebar_visible: bool,
    /// The layout picked for it, where that isn't Yori's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// What the person changed in the layouts it showed, by the layout.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layout_changes: Vec<OrUnknown<SavedLayoutChange>>,
    /// The terminals its blocks show, private to this window.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub block_terminals: Vec<SavedTerminal>,
    /// Tab choices by layout and node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub block_tabs: Vec<SavedPanes>,
    /// Stack choices by layout and node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack_turns: Vec<SavedTurn>,
    /// The sessions' tabs it holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<SavedTabRef>,
    /// The tab it shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<SavedTabRef>,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

impl Saved {
    /// Whether `window` holds a tab that comes back at a launch: a
    /// session's, a file's or a browser's.
    pub fn holds_tabs(&self, window: &SavedAppWindow) -> bool {
        let here = |w: &Option<String>| w.as_ref() == Some(&window.id);
        !window.tabs.is_empty()
            || self.files.viewers.iter().any(|v| here(&v.window))
            || self.browsers.iter().any(|b| here(&b.window))
    }

    /// Leave out the windows that hold no tab, but those that may be
    /// without one (`stays`, by id). There is always one left: the front
    /// one, if it comes to that.
    pub fn drop_windows_without_tabs(&mut self, stays: impl Fn(&str) -> bool) {
        let mut windows = std::mem::take(&mut self.windows);
        let front = windows.last().cloned();
        windows.retain(|w| stays(&w.id) || self.holds_tabs(w));
        if windows.is_empty() {
            windows.extend(front);
        }
        self.windows = windows;
    }
}
