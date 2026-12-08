//! Showing a machine or a section in the sidebar, and scrolling its rows.

use super::super::machines::MachineId;
use super::Workspace;

impl Workspace {
    /// Show machine `id` in the sidebar: the full sidebar, from the rail,
    /// scrolled so its row is at the top, expanded.
    pub fn reveal_machine(&mut self, id: &MachineId) {
        if self.sidebar_shown() == super::ShownSidebar::Rail {
            self.open_sidebar();
        }
        if self.machines.collapsed.remove(id) {
            self.keep_machines();
            self.layout_changed = true;
        }
        let (rows, total) = super::super::sidebar::rows(self);
        let view = super::super::sidebar::split(self, self.win().window.1).machines;
        if let Some(y) = super::super::sidebar::scroll_to(&rows, id) {
            self.win_mut().sidebar_scroll = y.min((total - view).max(0.0));
        }
    }

    /// Show the section `label` starts ("SHARED WITH YOU", "AGENTS"): the
    /// full sidebar, scrolled to it (the rail's icons).
    pub fn reveal_section(&mut self, label: &str) {
        self.open_sidebar();
        // The agents panel is always in view, at the foot.
        if label == "AGENTS" {
            self.win_mut().agents_scroll = 0.0;
            return;
        }
        let (rows, total) = super::super::sidebar::rows(self);
        let view = super::super::sidebar::split(self, self.win().window.1).machines;
        let at = rows.iter().find(|r| matches!(&r.row, super::super::sidebar::Row::Section(s) if s.starts_with(label)));
        if let Some(r) = at {
            self.win_mut().sidebar_scroll = r.y.min((total - view).max(0.0));
        }
    }

    /// Scroll the sidebar's rows by `dy` logical pixels (down is positive),
    /// within them: the agents panel's when `y` (from the window's top) is
    /// in it, else the machines'.
    pub fn scroll_sidebar_at(&mut self, y: f32, dy: f32) {
        let split = super::super::sidebar::split(self, self.win().window.1);
        if split.agents > 0.0 && y >= split.agents_top {
            let (_, total) = super::super::sidebar::agent_rows(self);
            let max = (total - split.agents).max(0.0);
            self.win_mut().agents_scroll = (self.win_mut().agents_scroll + dy).clamp(0.0, max);
            return;
        }
        let (_, total) = super::super::sidebar::rows(self);
        let max = (total - split.machines).max(0.0);
        self.win_mut().sidebar_scroll = (self.win_mut().sidebar_scroll + dy).clamp(0.0, max);
    }

    /// Scroll the machines' rows by `dy` logical pixels (down is positive).
    pub fn scroll_sidebar(&mut self, dy: f32) {
        self.scroll_sidebar_at(0.0, dy);
    }
}
