//! The window's keys, clicks and hovers while a menu is open over the
//! panes that isn't the pane menu: the git menu or one of its pickers
//! over a changes view, the settings tab's drop-down list, and the narrow
//! settings tab's section button and its menu, which share the two places in
//! the window's code where such a menu takes a key or a click. None reaches a
//! program.

use super::*;
use crate::model::workspace::{SectionMenu, SectionMenuHit};

impl App {
    /// A key while the git menu, a picker or a drop-down list is open, or
    /// the section button or its menu has the keys. Whether one took it.
    pub(super) fn menu_key(&mut self, press: &KeyPress) -> bool {
        if self.workspace.git_over().is_some() {
            self.git_over_key(press);
            return true;
        }
        if self.workspace.win().dropdown.is_some() {
            self.dropdown_key(press);
            return true;
        }
        self.section_menu_key(press)
    }

    /// A click on `target` while a drop-down list, the git menu, a picker
    /// or the section menu is open: a row picks (the left button only), a
    /// drop-down button opens its list in place of the one open (or closes
    /// its own), anywhere else closes it; or on the section button.
    /// Whether one took it.
    pub(super) fn menu_click(&mut self, target: &Target, button: yori_vt::MouseButton) -> bool {
        if self.workspace.win().dropdown.is_some() {
            self.redraw();
            let left = button == yori_vt::MouseButton::Left;
            match target {
                Target::DropdownItem(i) if left => self.dropdown_pick(Some(*i)),
                Target::DropdownButton(row) if left => self.workspace.toggle_dropdown(*row),
                Target::DropdownItem(_) | Target::DropdownCard => {}
                _ => self.workspace.win_mut().dropdown = None,
            }
            return true;
        }
        if self.workspace.git_over().is_some() {
            self.redraw();
            self.git_over_click(target.clone(), button);
            return true;
        }
        self.section_menu_click(target, button)
    }

    /// A key while the settings tab's section button or its menu has the
    /// keys: whether it took it. Open, an app chord closes the menu and
    /// runs, and nothing else reaches past it; the button takes only its
    /// own keys.
    fn section_menu_key(&mut self, press: &KeyPress) -> bool {
        if self.workspace.section_menu() == SectionMenu::Idle {
            return false;
        }
        if press.action == KeyAction::Release {
            return self.app_keys.remove(&press.code);
        }
        let open = matches!(self.workspace.section_menu(), SectionMenu::Open { .. });
        if open
            && let Some(chord) = press.chord(self.platform)
            && let Some(command) = self.workspace.keymap.app_command(&chord)
        {
            self.workspace.section_menu_left();
            self.app_keys.insert(press.code);
            let args = self.workspace.keymap.args(&chord);
            let _ = self.run_command(command, &args);
            self.redraw();
            return true;
        }
        let before = self.workspace.settings_section;
        if !self.workspace.section_menu_key(press.chord_key()) {
            return false;
        }
        if self.workspace.settings_section != before {
            self.font_field = None;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        true
    }

    /// A click on the section button, or anywhere while its menu is open:
    /// the button opens or closes the menu, a row picks (the left button
    /// only); anywhere else the menu closes (open, the click does nothing
    /// more) and the button lets the keys go. Whether it took the click.
    fn section_menu_click(&mut self, target: &Target, button: yori_vt::MouseButton) -> bool {
        let open = matches!(self.workspace.section_menu(), SectionMenu::Open { .. });
        match target {
            Target::SettingsMenu(SectionMenuHit::Button) => self.workspace.section_button_clicked(),
            Target::SettingsMenu(SectionMenuHit::Row(section)) if button == yori_vt::MouseButton::Left => {
                self.font_field = None;
                self.workspace.section_picked(*section);
            }
            Target::SettingsMenu(SectionMenuHit::Row(_) | SectionMenuHit::Card) => {}
            _ => {
                self.workspace.section_menu_left();
                if !open {
                    return false;
                }
            }
        }
        self.redraw();
        true
    }

    /// The pointer is over `hover` now: a submenu of the git menu or a quick
    /// action group dropdown/flyout opens beside what is hovered.
    pub(super) fn set_hover(&mut self, hover: Option<Target>, rect: Option<crate::model::layout::Rect>) {
        if let Some(Target::GitMenu(hit)) = &hover {
            self.workspace.git_menu_hover(hit);
        }
        self.hover_quick_groups(hover.as_ref(), rect);
        self.ui_mut().hover = hover;
    }

    fn hover_quick_groups(&mut self, hover: Option<&Target>, rect: Option<crate::model::layout::Rect>) {
        if self.ui().drag.is_some() {
            self.workspace.close_hover_group_menu();
            return;
        }
        self.hover_group_trigger(hover);
        self.hover_new_tab_flyout(hover, rect);
        self.hover_more_flyout(hover, rect);
    }

    fn hover_group_trigger(&mut self, hover: Option<&Target>) {
        use super::quick_actions_group::GroupHit;
        match hover {
            Some(Target::QuickGroup(id, at, anchor)) => {
                self.workspace.hover_group_menu(id.clone(), at.clone(), *anchor);
            }
            Some(Target::GroupMenu(GroupHit::Item(..) | GroupHit::Card)) => {}
            _ => self.workspace.close_hover_group_menu(),
        }
    }

    fn hover_new_tab_flyout(&mut self, hover: Option<&Target>, rect: Option<crate::model::layout::Rect>) {
        use super::quick_actions_group::GroupHit;
        if self.workspace.win().new_tab_menu.is_none() {
            return;
        }
        match hover {
            Some(Target::NewTabItem(i, _)) => {
                if let Some(r) = rect {
                    self.workspace.hover_new_tab_row(*i, r);
                }
            }
            Some(Target::NewTabCard | Target::GroupMenu(GroupHit::FlyoutItem(..) | GroupHit::FlyoutCard)) => {}
            _ => self.workspace.clear_new_tab_flyout(),
        }
    }

    fn hover_more_flyout(&mut self, hover: Option<&Target>, rect: Option<crate::model::layout::Rect>) {
        use super::quick_actions::MoreHit;
        use super::quick_actions_group::GroupHit;
        if self.workspace.win().quick_more.is_none() {
            return;
        }
        match hover {
            Some(Target::MoreMenu(MoreHit::Item(i, _))) => {
                if let Some(r) = rect {
                    self.workspace.hover_more_row(*i, r);
                }
            }
            Some(
                Target::MoreMenu(MoreHit::Card) | Target::GroupMenu(GroupHit::FlyoutItem(..) | GroupHit::FlyoutCard),
            ) => {}
            _ => self.workspace.clear_more_flyout(),
        }
    }

    /// A key while the git menu or a picker is open. The arrows move, →
    /// or Enter opens a submenu or picks, ← or Escape closes; a picker's
    /// other keys type in its filter, and a paste goes there too.
    fn git_over_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        if let Some(chord) = press.chord(self.platform)
            && let Some(command) = self.workspace.keymap.app_command(&chord)
        {
            if command == Command::Paste {
                if let Err(why) = self.paste_into_field() {
                    self.workspace.say(why);
                }
                return;
            }
            self.workspace.close_git_over();
            let args = self.workspace.keymap.args(&chord);
            let _ = self.run_command(command, &args);
            return;
        }
        let plain = press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead;
        let text = if plain { press.text.as_str() } else { "" };
        self.workspace.git_over_key(press.chord_key(), text);
    }

    /// A click while the git menu or a picker is open: a row picks (the
    /// left button only), anywhere outside closes it.
    fn git_over_click(&mut self, target: Target, button: yori_vt::MouseButton) {
        let hit = match target {
            Target::GitMenu(hit) => Some(hit),
            _ => None,
        };
        let picks = matches!(hit, Some(crate::model::git_menu::Hit::Row { .. } | crate::model::git_menu::Hit::Pick(_)));
        if picks && button != yori_vt::MouseButton::Left {
            return;
        }
        self.workspace.git_over_click(hit);
    }
}
