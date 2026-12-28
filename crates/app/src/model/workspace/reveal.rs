//! Showing a machine, a pin or a section in the sidebar, and scrolling its
//! rows.

use super::super::files as f;
use super::super::machines::MachineId;
use super::super::sidebar::Row;
use super::Workspace;
use crate::model::blocks::{AGENTS, MACHINES, NodeId};
use crate::model::sidebar::Section;
use yori_client::PinId;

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
        let view = self.machines_view();
        if let Some(y) = super::super::sidebar::scroll_to(&rows, id) {
            self.win_mut().sidebar_scroll = y.min(self.sidebar_most(total, view));
            self.win_mut().sidebar_anchor = None;
        }
    }

    /// Show `machine`'s pin `pin` in the sidebar: the full sidebar, from
    /// the rail, its machine and its group unfolded (as their own clicks
    /// would), and its row kept at the top of the rows until the person
    /// scrolls them.
    pub(super) fn reveal_pin(&mut self, machine: &MachineId, pin: PinId) {
        if self.sidebar_shown() == super::ShownSidebar::Rail {
            self.open_sidebar();
        }
        if self.machines.collapsed.remove(machine) {
            self.keep_machines();
            self.layout_changed = true;
        }
        let shown = self.shown_pins(machine);
        if let Some(group) = f::group_of(&shown, pin)
            && self.files.collapsed.remove(&(machine.clone(), group.id))
        {
            self.layout_changed = true;
        }
        self.win_mut().sidebar_anchor = Some((machine.clone(), pin));
        self.settle_sidebar_anchor();
    }

    /// The rows are laid out again: a pin kept at the top of the rows
    /// (Jump anywhere's) is scrolled to where its row is now, within the
    /// rows; once its row isn't drawn, it is let go.
    pub fn settle_sidebar_anchor(&mut self) {
        let Some((machine, pin)) = self.win().sidebar_anchor.clone() else { return };
        let (rows, total) = super::super::sidebar::rows(self);
        let view = self.machines_view();
        let row =
            rows.iter().find(|r| matches!(&r.row, Row::Pin { machine: m, pin: p, .. } if *m == machine && *p == pin));
        match row {
            Some(r) => self.win_mut().sidebar_scroll = r.y.min(self.sidebar_most(total, view)),
            None => self.win_mut().sidebar_anchor = None,
        }
    }

    /// Show `section`: the
    /// full sidebar, scrolled to it (the rail's icons).
    pub fn reveal_section(&mut self, section: Section) {
        self.open_sidebar();
        // The agents panel is always in view, at the foot.
        if section == Section::Agents {
            self.win_mut().agents_scroll = 0.0;
            return;
        }
        let (rows, total) = super::super::sidebar::rows(self);
        let view = self.machines_view();
        let at = rows.iter().find(|r| matches!(&r.row, super::super::sidebar::Row::Section(s) if *s == section));
        if let Some(r) = at {
            self.win_mut().sidebar_scroll = r.y.min(self.sidebar_most(total, view));
            self.win_mut().sidebar_anchor = None;
        }
    }

    /// Scroll the sidebar's `list`, the machines or the agents, by `dy`
    /// logical pixels (down is positive), within its rows.
    pub fn scroll_list(&mut self, list: NodeId, dy: f32) {
        if list == AGENTS {
            let (_, total) = super::super::sidebar::agent_rows(self);
            let view = self.places_unfolded().spot(AGENTS).map_or(0.0, |agents| agents.content.h);
            let win = self.win_mut();
            win.agents_scroll = (win.agents_scroll + dy).clamp(0.0, (total - view).max(0.0));
            return;
        }
        let (_, total) = super::super::sidebar::rows(self);
        let max = self.sidebar_most(total, self.machines_view());
        let win = self.win_mut();
        win.sidebar_scroll = (win.sidebar_scroll + dy).clamp(0.0, max);
        win.sidebar_anchor = None;
    }

    /// How high the machines' rows' view is, the sidebar open.
    pub(super) fn machines_view(&self) -> f32 {
        self.places_unfolded().spot(MACHINES).map_or(0.0, |machines| machines.content.h)
    }

    /// How far the machines' rows scroll, `total` high in a `view`.
    fn sidebar_most(&self, total: f32, view: f32) -> f32 {
        (total + self.win().sidebar_fields - view).max(0.0)
    }
}
