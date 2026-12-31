//! Keys an overlay open over the window takes: a question, Jump anywhere,
//! the menus, a person card, the Share dialog, the relay warning, the SSH
//! address card and Add a machine's card. None reaches a program while
//! one is open.

use super::super::App;
use super::super::input::KeyPress;
use crate::model::commands::Command;
use yori_vt::KeyAction;

impl App {
    /// `press`, if an overlay over the window took it.
    pub(super) fn overlay_took_key(&mut self, press: &KeyPress) -> bool {
        if self.layout_captures() {
            return self.menu_took_key(press) || self.card_took_key(press) || self.layout_overlay_key(press);
        }
        self.panel_key(press) || self.menu_took_key(press) || self.card_took_key(press) || self.catalogue_key(press)
    }

    /// `press`, if a lifted tab or pane, a question, Jump anywhere or a
    /// menu took it.
    fn menu_took_key(&mut self, press: &KeyPress) -> bool {
        // Escape puts a lifted tab or pane back, and
        // reaches nothing else.
        if press.action == KeyAction::Press && press.chord_key() == Some("escape") && self.cancel_drag() {
            return true;
        }
        // A question, Jump anywhere (and the settings form's field), the
        // new-tab menu, the pane menu and a person card each have the
        // keyboard while open; so have the settings tab's drop-down list,
        // and the git menu or its picker.
        if self.workspace.win().prompt.is_some() {
            self.prompt_key(press);
        } else if self.workspace.win().jump.is_some() {
            self.jump_key(press);
        } else if self.quick_or_tab_menu_key(press) {
        } else if self.workspace.win().pane_menu.is_some() {
            self.pane_menu_key(press);
        } else if self.workspace.win().sidebar_menu.is_some() {
            self.sidebar_menu_key(press);
        } else if self.workspace.win().person_card.is_some() {
            self.person_card_key(press);
        } else {
            return self.menu_key(press);
        }
        true
    }

    fn quick_or_tab_menu_key(&mut self, press: &KeyPress) -> bool {
        let win = self.workspace.win();
        if win.new_tab_menu.is_some() {
            self.new_tab_menu_key(press);
        } else if win.quick_more.is_some() {
            self.more_menu_key(press);
        } else if win.quick_group.as_ref().is_some_and(|g| g.pinned) {
            self.group_menu_key(press);
        } else {
            return false;
        }
        true
    }

    /// `press`, if the Share dialog, the relay warning, the SSH address
    /// card or Add a machine's card took it.
    fn card_took_key(&mut self, press: &KeyPress) -> bool {
        if self.workspace.win().share.is_some() {
            self.share_key(press);
        } else if self.workspace.machine_settings.relay_warning.is_some() {
            self.relay_warning_key(press);
        } else if self.workspace.win().ssh_card.is_some() {
            self.ssh_address_key(press);
        } else if self.workspace.win().setup.is_some() {
            self.setup_key(press);
        } else if self.workspace.win().agent_picker.is_some() {
            self.agent_picker_key(press);
        } else if self.workspace.connect_here() {
            self.connect_key(press);
        } else {
            return false;
        }
        true
    }

    /// A question's keys: a new press of Enter answers yes, Escape no.
    fn prompt_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            return;
        }
        self.redraw();
        match press.chord_key() {
            // Not the Enter still held from what asked.
            Some("enter") if press.action == KeyAction::Press => self.workspace.answer_enter(),
            Some("escape") => self.workspace.answer(false),
            _ => {}
        }
    }

    /// The Share dialog's keys: Escape closes it, or refuses the join it
    /// asks about; nothing typed answers anything.
    fn share_key(&mut self, press: &KeyPress) {
        if press.action != KeyAction::Release && press.chord_key() == Some("escape") {
            self.workspace.share_escape();
            self.redraw();
        }
    }

    /// The warning that a machine's relay stays on: Escape or Enter keeps
    /// it on.
    fn relay_warning_key(&mut self, press: &KeyPress) {
        if press.action != KeyAction::Release && matches!(press.chord_key(), Some("escape" | "enter")) {
            self.workspace.keep_relay_on();
            self.redraw();
        }
    }

    /// The SSH address card's keys, and a paste into it.
    fn ssh_address_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            return;
        }
        self.redraw();
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        if bound == Some(Command::Paste) {
            let _ = self.paste_into_field();
            return;
        }
        let plain = press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead;
        let text = if plain { press.text.clone() } else { String::new() };
        self.workspace.ssh_card_key(press.chord_key(), &text);
    }
}
