//! Keyboard navigation for quick action popovers (`···` / `⚡`), pinned quick
//! action group dropdowns, and group flyout submenus inside `+` / `⚡` / `···`.

use super::App;
use super::input::KeyPress;
use super::quick_actions::MoreHit;
use super::scene::Target;
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use yori_vt::KeyAction;

impl App {
    /// Handle keys inside the `+` menu's open group flyout when keyboard focus
    /// is inside it.
    pub(super) fn new_tab_flyout_key(&mut self, press: &KeyPress) -> bool {
        let focused = self
            .workspace
            .win()
            .new_tab_menu
            .as_ref()
            .and_then(|m| m.flyout.as_ref())
            .is_some_and(|f| f.selected.is_some());
        if !focused {
            return false;
        }
        match press.chord_key() {
            Some("escape" | "left") => self.workspace.clear_new_tab_flyout(),
            Some("up") => self.workspace.new_tab_flyout_step(-1),
            Some("down") => self.workspace.new_tab_flyout_step(1),
            Some("enter") if press.action == KeyAction::Press => {
                let res = self.workspace.new_tab_flyout_pick(None);
                self.finish_quick_outcome(res);
            }
            // Swallow unused keys (like digits or →) while the flyout has focus.
            _ => {}
        }
        true
    }

    /// Screen rect of the currently selected row in the open `+` menu.
    pub(super) fn selected_new_tab_row_rect(&self) -> Rect {
        let fallback = Rect::new(0.0, 0.0, 0.0, 0.0);
        let Some(menu) = &self.workspace.win().new_tab_menu else { return fallback };
        let rows = self.workspace.new_tab_rows(&menu.machine);
        let Some(idx) = Workspace::new_tab_selected_index(menu, &rows) else { return fallback };
        self.ui()
            .scene
            .hits
            .iter()
            .find(|h| matches!(h.target, Target::NewTabItem(i, _) if i == idx))
            .map_or(fallback, |h| h.rect)
    }

    /// A key while a sidebar row's `···` or narrow pane bar's `⚡` popover is
    /// open: never reaches a program.
    pub(super) fn more_menu_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        if self.more_menu_app_command(press) || self.more_flyout_key(press) {
            return;
        }
        match press.chord_key() {
            Some("escape") => self.workspace.close_more_menu(),
            Some("up") => self.workspace.more_menu_step(-1),
            Some("down") => self.workspace.more_menu_step(1),
            Some("right") => {
                let row_rect = self.selected_more_row_rect();
                self.workspace.open_selected_more_flyout(row_rect);
            }
            Some("enter") if press.action == KeyAction::Press => self.more_enter_key(),
            _ => {}
        }
    }

    fn more_menu_app_command(&mut self, press: &KeyPress) -> bool {
        let Some(chord) = press.chord(self.platform) else { return false };
        let Some(command) = self.workspace.keymap.app_command(&chord) else { return false };
        self.workspace.close_more_menu();
        let args = self.workspace.keymap.args(&chord);
        let _ = self.run_command(command, &args);
        true
    }

    fn more_enter_key(&mut self) {
        let row_rect = self.selected_more_row_rect();
        if !self.workspace.open_selected_more_flyout(row_rect) {
            let res = self.workspace.more_menu_pick(None);
            self.finish_quick_outcome(res);
        }
    }

    fn more_flyout_key(&mut self, press: &KeyPress) -> bool {
        let focused = self
            .workspace
            .win()
            .quick_more
            .as_ref()
            .and_then(|m| m.flyout.as_ref())
            .is_some_and(|f| f.selected.is_some());
        if !focused {
            return false;
        }
        match press.chord_key() {
            Some("escape" | "left") => self.workspace.clear_more_flyout(),
            Some("up") => self.workspace.more_flyout_step(-1),
            Some("down") => self.workspace.more_flyout_step(1),
            Some("enter") if press.action == KeyAction::Press => {
                let res = self.workspace.more_flyout_pick(None);
                self.finish_quick_outcome(res);
            }
            // Swallow unused keys while the flyout has focus.
            _ => {}
        }
        true
    }

    fn selected_more_row_rect(&self) -> Rect {
        let fallback = Rect::new(0.0, 0.0, 0.0, 0.0);
        let Some(menu) = &self.workspace.win().quick_more else { return fallback };
        let rows = self.workspace.more_menu_rows(&menu.from);
        let Some(idx) = self.workspace.more_menu_selected_index(&rows) else { return fallback };
        self.ui()
            .scene
            .hits
            .iter()
            .find(|h| matches!(h.target, Target::MoreMenu(MoreHit::Item(i, _)) if i == idx))
            .map_or(fallback, |h| h.rect)
    }

    /// A key while a pinned quick action group dropdown is open.
    pub(super) fn group_menu_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        if let Some(chord) = press.chord(self.platform)
            && let Some(command) = self.workspace.keymap.app_command(&chord)
        {
            self.workspace.close_group_menu();
            let args = self.workspace.keymap.args(&chord);
            let _ = self.run_command(command, &args);
            return;
        }
        match press.chord_key() {
            Some("escape") => self.workspace.close_group_menu(),
            Some("up") => self.workspace.group_menu_step(-1),
            Some("down") => self.workspace.group_menu_step(1),
            Some("enter") if press.action == KeyAction::Press => {
                let res = self.workspace.group_menu_pick(None);
                self.finish_quick_outcome(res);
            }
            _ => {}
        }
    }
}
