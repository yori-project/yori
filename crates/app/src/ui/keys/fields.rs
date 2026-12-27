//! Keys a field with the keyboard takes: the chat composer while it has
//! it, the window's own text field, the settings form's font field, find,
//! and a Machines card's field or question. Their keys never reach a
//! program; the app's own chords still run, and the field lets go.

use super::super::App;
use super::super::input::KeyPress;
use crate::model::commands::Command;
use crate::model::find_keys::{FindPlace, find_command};
use yori_vt::KeyAction;

impl App {
    /// `press`, if a field with the keyboard took it.
    pub(super) fn field_took_key(&mut self, press: &KeyPress) -> bool {
        self.chat_took_key(press)
            || self.text_field_took_key(press)
            || self.snippet_form_took_key(press)
            || self.quick_actions_key(press)
            || self.font_field_took_key(press)
            || self.find_key(press)
            || self.machine_card_took_key(press)
    }

    /// `press`, if the window's own text field (the viewer's find, a
    /// group's name) took it; an app chord it doesn't take lets it go.
    fn text_field_took_key(&mut self, press: &KeyPress) -> bool {
        if self.ui().field.is_none() || press.action == KeyAction::Release {
            return false;
        }
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        let bound = bound.and_then(|c| find_command(c, Some(FindPlace::Viewer)));
        if bound.is_some() && !matches!(bound, Some(Command::Paste | Command::ViewerFind | Command::ViewerFindNext)) {
            self.ui_mut().field = None;
            return false;
        }
        self.app_keys.insert(press.code);
        match bound {
            Some(Command::Paste) => {
                let _ = self.paste_into_field();
            }
            Some(Command::ViewerFind | Command::ViewerFindNext) => self.field_enter(),
            _ => self.text_field_key(press),
        }
        true
    }

    /// `press`, if the settings form's font field took it; an app chord
    /// but a paste lets it go.
    fn font_field_took_key(&mut self, press: &KeyPress) -> bool {
        if self.font_field.is_none() || !self.workspace.settings_shown() || press.action == KeyAction::Release {
            return false;
        }
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        if bound.is_some() && bound != Some(Command::Paste) {
            self.font_field = None;
            return false;
        }
        // The field's keys never reach a program, released either.
        self.app_keys.insert(press.code);
        if bound == Some(Command::Paste) {
            let _ = self.paste_into_field();
        } else {
            self.field_key(press);
        }
        true
    }

    /// `press`, if a Machines card's field, or its question, took it; an
    /// app chord but a paste puts the field back. Shown elsewhere, the
    /// field lets go.
    fn machine_card_took_key(&mut self, press: &KeyPress) -> bool {
        if self.workspace.machine_settings.typing.is_some() && !self.workspace.settings_shown() {
            self.workspace.leave_card_field();
        }
        if !self.workspace.machine_settings_keys() || press.action == KeyAction::Release {
            return false;
        }
        let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
        if bound.is_some() && bound != Some(Command::Paste) {
            self.workspace.leave_card_field();
            return false;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        if bound != Some(Command::Paste) {
            let plain = press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead;
            let text = if plain { press.text.clone() } else { String::new() };
            self.workspace.card_key(press.chord_key(), &text);
        } else if self.workspace.machine_settings.typing.is_some() {
            let _ = self.paste_into_field();
        }
        true
    }
}
