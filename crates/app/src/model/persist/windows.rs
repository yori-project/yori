//! Which saved windows hold a tab that comes back.

use super::{Saved, SavedAppWindow};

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
