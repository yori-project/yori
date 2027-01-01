//! Scrolling over a pane: the wheel reported to a program that has the
//! mouse, cursor keys for alternate scroll, or the pane's own history,
//! bounded a display refresh. Its own module as the wheel's one path.

use super::scene::Target;
use super::viewer_controls::Zoom;
use super::{App, share, sidebar_pointer};
use std::time::Instant;
use yori_vt::MouseAction;

/// The most wheel reports one scroll sends a program; and the most cursor
/// keys alternate scroll sends in one display refresh, however many
/// scroll events a trackpad's fling makes in it.
const WHEEL_REPORTS: usize = 10;

impl App {
    fn scroll_intercepted(&mut self, x: f32, y: f32, rows: isize) -> bool {
        if self.layout_in_transition() {
            return true;
        }
        if let Some(jump) = self.workspace.win_mut().jump.as_mut() {
            jump.scroll(rows);
            self.redraw();
            return true;
        }
        if self.layout_captures() {
            if self.scroll_dropdown(rows) {
                self.redraw();
            } else if self.workspace.win().prompt.is_none() {
                self.scroll_layout(Some((x, y)), rows as f32 * 24.);
            }
            return true;
        }
        self.scroll_over_layout(x, y, rows)
            || self.scroll_browser_or_sidebar(x, y, rows)
            || self.scrolled_settings_at((x, y), rows)
    }

    fn scroll_over_layout(&mut self, x: f32, y: f32, rows: isize) -> bool {
        let panel = &self.workspace.win().panel;
        if (panel.side_visible() || panel.browser.enlarged().is_some()) && self.over_panel(x, y) {
            return true;
        }
        self.forget_panel_input();
        if self.workspace.win().setup.is_some() {
            let last = self.ui().scene.setup_last_line;
            self.workspace.scroll_setup(rows, last);
            self.redraw();
            return true;
        }
        if self.scroll_share(x, y, rows) {
            return true;
        }
        if self.scroll_dropdown(rows) {
            self.redraw();
            return true;
        }

        self.overlay_open()
    }

    fn scroll_dropdown(&mut self, rows: isize) -> bool {
        if self.workspace.win().dropdown.is_some() {
            self.workspace.dropdown_scroll(rows);
            return true;
        }
        if self.workspace.win().new_tab_menu.is_none() {
            return false;
        }
        let first = self.ui().scene.hits.iter().find_map(|h| match h.target {
            Target::NewTabItem(i, _) => Some(i),
            _ => None,
        });
        if let (Some(first), Some(menu)) = (first, self.workspace.win_mut().new_tab_menu.as_mut()) {
            menu.top = Some(first.saturating_add_signed(rows));
            menu.flyout = None;
        }
        true
    }

    /// Scroll over the pane at `(x, y)` by `rows` (up is negative): the
    /// program's wheel, if it has the mouse; on the alternate screen
    /// cursor keys (alternate scroll, mode 1007),
    /// so pagers scroll; else the pane's own view. Only a pane that drives
    /// sends the program anything, and Shift+wheel always scrolls the view.
    pub(super) fn scroll_at(&mut self, x: f32, y: f32, rows: isize) {
        if self.scroll_intercepted(x, y, rows) {
            return;
        }
        let cell = self.cell_there(x, y);
        // Over the Agents view: its rows scroll.
        let over_agents = self.ui().scene.hits.iter().any(|h| h.target == Target::AgentsPage && h.rect.contains(x, y));
        if over_agents {
            let most = self.ui().scene.agents.as_ref().map_or(0.0, |d| d.most);
            if self.workspace.scroll_agents_view(rows as f32 * cell.1, most) {
                self.redraw();
            }
            return;
        }
        // Over the chat panel's list: it scrolls, up from
        // its newest entry.
        let over_chat = self
            .ui()
            .scene
            .hits
            .iter()
            .any(|h| h.target == Target::Chat(crate::model::chat::panel::Hit::List) && h.rect.contains(x, y));
        if over_chat {
            let most = self.ui().scene.chat_most.map_or(0.0, |(most, _)| most);
            self.workspace.chat_scroll(-(rows as f32) * cell.1, most);
            self.redraw();
            return;
        }
        if self.scrolled_shells_at((x, y), rows) {
            return;
        }
        // Over a history tab: its list scrolls.
        let history = self.ui().scene.hits.iter().rev().find_map(|h| match &h.target {
            Target::History(p, _) if h.rect.contains(x, y) => Some(*p),
            _ => None,
        });
        if let Some(pane) = history {
            let most = self.ui().scene.history_most.iter().find(|(p, _)| *p == pane).map_or(0, |(_, m)| *m);
            if self.workspace.scroll_history(pane, rows, most) {
                self.redraw();
            }
            return;
        }
        // Over a worktrees tab's list, tree or text: that scrolls.
        if self.scrolled_worktrees_at((x, y), rows) {
            return;
        }
        // Over a changes view: its file list or its diff scrolls.
        let view = self.ui().scene.hits.iter().rev().find_map(|h| match &h.target {
            Target::Changes(p, crate::model::changes::Hit::Files) if h.rect.contains(x, y) => Some((*p, true)),
            Target::Changes(p, crate::model::changes::Hit::Diff) if h.rect.contains(x, y) => Some((*p, false)),
            _ => None,
        });
        if let Some((pane, files)) = view {
            if self.workspace.scroll_changes(pane, rows, files) {
                self.redraw();
            }
            return;
        }
        let pane = self.ui().scene.hits.iter().rev().find_map(|h| match h.target {
            Target::Pane(p) if h.rect.contains(x, y) => Some(p),
            _ => None,
        });
        let Some(pane) = pane else { return };
        if self.scroll_rich_viewer(pane, rows) {
            return;
        }
        let shift = self.modifiers.held.shift;
        if self.reports_mouse(pane, shift) {
            let button = if rows < 0 { yori_vt::MouseButton::WHEEL_UP } else { yori_vt::MouseButton::WHEEL_DOWN };
            for _ in 0..rows.unsigned_abs().min(WHEEL_REPORTS) {
                self.report_mouse(pane, x, y, MouseAction::Press, Some(button));
            }
            return;
        }
        let driving = self.workspace.panes.get(&pane).filter(|p| !shift && p.is_driving() && p.status.takes_keys());
        if driving.is_some_and(|p| p.screen.alternate_scroll(0, 0).is_some()) {
            // At most WHEEL_REPORTS keys a display refresh: what a fling's
            // events ask for past that is dropped, not carried forward, so
            // a pager stops when the fingers do.
            let room = self.wheel_keys.take(Instant::now(), self.refresh, WHEEL_REPORTS, rows.unsigned_abs());
            let keys = driving.and_then(|p| p.screen.alternate_scroll(rows, room)).unwrap_or_default();
            // Not timed as typing: the echo measure is for keys pressed.
            self.workspace.keys_to(pane, keys);
            return;
        }
        self.workspace.scroll(pane, rows);
        self.redraw();
    }

    // The Share dialog always uses the person's own font.
    fn scroll_share(&mut self, x: f32, y: f32, rows: isize) -> bool {
        if self.workspace.win().share.is_none() {
            return false;
        }
        let shift = rows as f32 * self.personal_cell().1 * 2.0;
        let scene = &self.ui().scene;
        let over = scene.hits.iter().any(|h| h.target == Target::Share(share::Hit::Card) && h.rect.contains(x, y));
        let most = scene.share_overflow;
        if over && let Some(share) = self.workspace.win_mut().share.as_mut() {
            let to = (share.scroll + shift).clamp(0.0, most);
            if to != share.scroll {
                share.scroll = to;
                self.redraw();
            }
        }
        true
    }

    /// Scroll the settings tab, if `at` is over its page: its Machines section,
    /// a part of its App section that scrolls on its own, or that section.
    fn scrolled_settings_at(&mut self, (x, y): (f32, f32), rows: isize) -> bool {
        let cell = self.cell_there(x, y);
        if !self.ui().scene.hits.iter().any(|h| h.target == Target::SettingsPage && h.rect.contains(x, y)) {
            return false;
        }
        if self.workspace.settings_section == crate::model::workspace::Section::Machines {
            self.workspace.scroll_machine_settings(rows as f32 * cell.1);
            self.redraw();
            return true;
        }
        if !self.scroll_part_of_settings(x, y, rows) {
            // Held within what there is as it was drawn, so `state` never
            // says more than the next frame shows.
            let to = self.workspace.settings_scroll + rows as f32 * cell.1;
            self.workspace.settings_scroll = to.clamp(0.0, self.workspace.settings_most);
            self.redraw();
        }
        true
    }

    /// Scroll a viewer pane horizontally if the pointer is over one.
    pub(super) fn scroll_viewer_horizontal(&mut self, x: f32, y: f32, cols: isize) -> bool {
        let cell = self.cell_there(x, y);
        if self.over_panel(x, y) {
            return true;
        }
        self.forget_panel_input();
        if self.overlay_open() {
            return false;
        }
        let pane = self.ui().scene.hits.iter().rev().find_map(|h| match h.target {
            Target::Pane(p) if h.rect.contains(x, y) => Some(p),
            _ => None,
        });
        let Some(pane) = pane else { return false };
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return false };
        if v.shows_image_canvas() {
            self.pan_viewer(pane, (-(cols as f32) * cell.0 * 2.0, 0.0));
        } else {
            v.scroll_horizontal(cols);
        }
        self.redraw();
        true
    }

    fn scroll_browser_or_sidebar(&mut self, x: f32, y: f32, rows: isize) -> bool {
        let cell = self.cell_there(x, y);
        if self.browser_scroll_at(x, y, rows) {
            return true;
        }
        let Some(ui) = self.wins.get(&self.ui_current) else { return false };
        let before = self.workspace.win().scrolls().clone();
        if sidebar_pointer::wheel(&mut self.workspace, &ui.scene.places, (x, y), rows as f32 * cell.1) {
            if *self.workspace.win().scrolls() != before {
                self.redraw();
            }
            return true;
        }
        false
    }

    /// The wheel over a part of Settings that scrolls by itself. Whether one
    /// was there.
    fn scroll_part_of_settings(&mut self, x: f32, y: f32, rows: isize) -> bool {
        self.scroll_snippet_command(x, y, rows) || self.scroll_quick_panel((x, y), rows)
    }

    /// The wheel over a Markdown preview, which scrolls it, or over a picture,
    /// which moves one larger than its pane; with Ctrl or ⌘ held, it zooms.
    fn scroll_rich_viewer(&mut self, pane: crate::model::layout::PaneId, rows: isize) -> bool {
        let cell = self.pane_cell(pane);
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return false };
        if v.shows_markdown_preview() {
            v.scroll_markdown(rows as f32 * cell.1 * 2.0);
            self.redraw();
            return true;
        }
        if v.shows_image_canvas() {
            if self.modifiers.held.ctrl || self.modifiers.held.logo {
                self.zoom_viewer(pane, if rows < 0 { Zoom::In } else { Zoom::Out });
            } else {
                self.pan_viewer(pane, (0.0, -(rows as f32) * cell.1 * 2.0));
            }
            self.redraw();
            return true;
        }
        false
    }
}
