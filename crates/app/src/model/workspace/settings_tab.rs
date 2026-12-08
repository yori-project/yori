//! The settings tab and the window's own tabs, which no session has.

use super::super::layout::PaneId;
use super::Workspace;

impl Workspace {
    /// Go to the settings tab, opening it at the strip's end: it is no
    /// session's, so it sits after every group.
    pub(super) fn open_settings(&mut self) {
        if let Some(pane) = self.settings_tab
            && self.layout.focus(pane)
        {
            return;
        }
        let pane = self.layout.new_pane_id();
        let tab = self.layout.new_tab_id();
        self.settings_tab = Some(pane);
        self.strip.settings = Some(tab);
        self.rebuild();
        self.layout.focus(pane);
        self.relayout();
    }

    /// Whether the settings tab is the one shown.
    pub fn settings_shown(&self) -> bool {
        self.settings_tab.is_some() && self.layout.focused() == self.settings_tab
    }

    /// Whether `pane` is one of the window's own tabs (settings, the
    /// Agents view), which no session has.
    pub fn is_own_tab(&self, pane: PaneId) -> bool {
        Some(pane) == self.settings_tab || self.is_agents_view(pane)
    }
}
