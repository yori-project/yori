//! The pointer and keys: focus, tabs and dividers clicked or dragged, the
//! window resized, and keys, selections and scrolling for the focused pane.

use super::super::commands::Command;
use super::super::layout::{Axis, PaneId, TabId, WindowId};
use super::super::predict::Key;
use super::Workspace;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;

impl Workspace {
    /// Focus `pane` by click or keyboard.
    pub fn focus(&mut self, pane: PaneId) {
        let chosen = match self.window_of_block(pane) {
            Some(window) => self.layout.focus_aside(window, pane),
            None => self.chosen_pane() != Some(pane) && self.layout.focus(pane),
        };
        if chosen {
            self.presentation.open_marks.remove(&pane);
            self.layout_changed = true;
        }
    }

    /// A deliberate selection supersedes any window selection that is
    /// still waiting for its machine's first listing.
    pub(super) fn prepare_tab_choice(&mut self, window: WindowId) {
        if window == self.layout.current() && self.win().tree.is_some() {
            self.reveal_stacked(crate::model::blocks::Block::Panes);
        }
        self.prepare_groups(window);
        self.strip.window_selected.retain(|(w, ..)| *w != window);
    }

    /// Show tab `tab` (it was clicked).
    pub fn show_tab(&mut self, tab: TabId) {
        if let Some(window) = self.layout.window_of(tab) {
            self.prepare_tab_choice(window);
        }
        if self.layout.show(tab) {
            self.relayout();
            self.layout_changed = true;
        }
    }

    /// Show tab `tab`, picked by id from a list that may be older than it
    /// (Jump anywhere); refused once it has closed.
    pub fn show_tab_if_open(&mut self, tab: TabId) -> Result<(), Said> {
        if self.layout.tab(tab).is_none() {
            return Err(refusals::tab_closed().into());
        }
        self.show_tab(tab);
        Ok(())
    }

    /// Drag the divider at `path` of the tab shown so it sits at `at`
    /// (window pixels along its axis); refused where a pane would get too small.
    pub fn drag_divider(&mut self, path: &[bool], at: f32) {
        let (Some(g), Some(tab)) = (self.win().geometry, self.layout.active()) else { return };
        let id = tab.id;
        let Some(area) = g.pane_area else { return };
        let Some(divider) = tab.root.dividers(area, g.gap).into_iter().find(|d| d.path == path) else { return };
        let ratio = match divider.axis {
            Axis::Right => (at - divider.area.x - g.gap / 2.0) / (divider.area.w - g.gap).max(1.0),
            Axis::Down => (at - divider.area.y - g.gap / 2.0) / (divider.area.h - g.gap).max(1.0),
        };
        self.set_ratio(id, path, ratio);
    }

    /// Even out the split at `path` of the tab shown (its divider was double-clicked).
    pub fn even_divider(&mut self, path: &[bool]) {
        if let Some(id) = self.layout.active().map(|t| t.id) {
            self.set_ratio(id, path, 0.5);
        }
    }

    fn set_ratio(&mut self, tab: TabId, path: &[bool], ratio: f32) {
        self.set_ratio_of(tab, path, ratio);
    }

    /// The window was resized or moved.
    pub fn set_window(&mut self, size: (f32, f32), position: Option<(i32, i32)>) {
        if self.win().window != size || (position.is_some() && self.win().window_position != position) {
            self.win_mut().window = size;
            if position.is_some() {
                self.win_mut().window_position = position;
            }
            self.folds_after_resize();
            self.layout_changed = true;
        }
    }

    /// Keys for the focused pane's program: sent while it drives; with
    /// nobody driving, the first takes it and is sent; into a pane someone
    /// else drives they go nowhere, and the pane says so (D26). A key sent
    /// brings the pane's view back to the live screen. The pane they went to.
    pub fn type_bytes(&mut self, bytes: Vec<u8>) -> Option<PaneId> {
        let pane = self.keyboard_pane()?;
        let key = Key::of(&bytes);
        if !self.panes.get(&pane).is_some_and(|p| p.is_driving()) {
            // Nothing is predicted there.
            return self.typed_while_not_driving(pane, bytes).then_some(pane);
        }
        let sent = self.keys_to(pane, bytes);
        if sent {
            let now = std::time::Instant::now();
            if let Some(p) = self.panes.get_mut(&pane) {
                p.pending_echo.get_or_insert(now);
            }
            self.guess(pane, key, now);
        }
        sent.then_some(pane)
    }

    /// The focused pane's selection, as plain text (⌘C), if it has one.
    pub fn selection_text(&self) -> Option<String> {
        if let Some((_, v)) = self.shown_viewer() {
            return v.selection_text().filter(|t| !t.is_empty());
        }
        let pane = self.keyboard_pane().and_then(|p| self.panes.get(&p))?;
        pane.screen.selection_text().filter(|t| !t.is_empty())
    }

    /// Select the focused pane's screen and its scrollback (⌘A).
    pub(super) fn select_all(&mut self) -> Result<(), Said> {
        if let Some(v) = self.keyboard_pane().and_then(|p| self.viewers.get_mut(&p)) {
            v.select_all();
            return Ok(());
        }
        let pane = self.keyboard_pane().and_then(|p| self.panes.get_mut(&p)).ok_or(refusals::no_pane())?;
        pane.screen.select_all().map(|_| ()).map_err(|e| refusals::selecting(Theirs::error(e)).into())
    }

    /// Whether an overlay over the window is open that takes no typed
    /// text and keeps it from everything under it: the Share dialog, a
    /// person card or "+N"'s list, the pane menu, and a settings row's
    /// drop-down list.
    pub fn typing_held_off(&self) -> bool {
        let win = self.win();
        win.share.is_some() || win.person_card.is_some() || win.pane_menu.is_some() || win.dropdown.is_some()
    }

    /// Whether what has been asked for and not yet handed over types into the
    /// focused pane.
    pub fn types_into_focused(&self) -> bool {
        let focused = self.keyboard_pane();
        self.effects.iter().any(|effect| matches!(effect, super::Effect::Input { pane, .. } if Some(*pane) == focused))
    }

    /// Whether the focused pane is a terminal's (not a viewer's or a
    /// changes view's).
    pub fn terminal_focused(&self) -> bool {
        self.keyboard_pane().is_some_and(|p| self.panes.contains_key(&p))
    }

    /// A line key, or text of your own, for the focused pane's program,
    /// sent as a key is: while it drives, or as the first key when nobody
    /// does (D26); into a pane someone else drives it goes nowhere, said.
    pub(super) fn send_keys(&mut self, bytes: &[u8]) -> Result<(), Said> {
        if !self.terminal_focused() {
            return Err(refusals::no_terminal().into());
        }
        self.type_bytes(bytes.to_vec());
        Ok(())
    }

    /// A scroll command on the focused pane's own view, or a
    /// viewer's: nothing reaches a program, so it works while watching.
    pub(super) fn scroll_view(&mut self, command: Command) -> Result<(), Said> {
        use yori_vt::Scroll;
        let pane = self.keyboard_pane().ok_or(refusals::no_pane())?;
        if let Some(v) = self.viewers.get_mut(&pane) {
            let page = v.rows.max(2) as isize - 1;
            match command {
                Command::ScrollLineUp => v.scroll(-1),
                Command::ScrollLineDown => v.scroll(1),
                Command::ScrollPageUp => v.scroll(-page),
                Command::ScrollPageDown => v.scroll(page),
                // A file has no prompts: ⌘↑ and ⌘↓ go to its top and end.
                Command::ScrollTop | Command::PreviousPrompt => v.scroll(isize::MIN / 2),
                _ => v.scroll(isize::MAX / 2),
            }
            return Ok(());
        }
        let p = self.panes.get_mut(&pane).ok_or(refusals::no_terminal())?;
        let page = p.cells.rows.max(2) as isize - 1;
        let to = match command {
            Command::PreviousPrompt => Scroll::Prompts(-1),
            Command::NextPrompt => Scroll::Prompts(1),
            Command::ScrollLineUp => Scroll::Rows(-1),
            Command::ScrollLineDown => Scroll::Rows(1),
            Command::ScrollPageUp => Scroll::Rows(-page),
            Command::ScrollPageDown => Scroll::Rows(page),
            Command::ScrollTop => Scroll::Top,
            _ => Scroll::Bottom,
        };
        // Guesses are drawn on the live screen only.
        p.predict.reset();
        p.screen.scroll_viewport(to);
        Ok(())
    }

    /// Scroll the view of the pane at `pane` by `rows` (up is negative):
    /// the pane's own, whoever drives.
    pub fn scroll(&mut self, pane: PaneId, rows: isize) {
        if let Some(p) = self.panes.get_mut(&pane) {
            if rows != 0 {
                // Guesses are drawn on the live screen only.
                p.predict.reset();
            }
            p.scroll(rows);
        }
        if let Some(v) = self.viewers.get_mut(&pane) {
            v.scroll(rows);
        }
    }
}
