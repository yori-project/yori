//! A key press, from the OS or the automation socket: what the window
//! does with it first (an open overlay, the switcher, the keymap), and else
//! the focused pane's program gets it encoded in its modes. Its own module
//! as the keyboard's way to programs.

use super::drag::Drag;
use super::input::KeyPress;
use super::{App, input};
use crate::model::commands::Command;
use crate::model::find_keys::{FindPlace, find_command};
use crate::model::layout::PaneId;
use std::time::Instant;
use yori_vt::{KeyAction, MouseAction};

impl App {
    /// A button held over a program that has the mouse when Jump anywhere
    /// or a question opens: the program hears it released where the
    /// pointer last was, so it isn't left dragging, and the drag ends
    /// (nothing more of the pointer reaches it until the overlay closes).
    pub(super) fn end_drag_under_overlay(&mut self) {
        if !self.overlay_open() {
            return;
        }
        if let Some(Drag::Report(pane, button)) = self.ui().drag {
            let (x, y) = self.ui().pointer;
            // As the release the person will make, at the last place it was.
            self.report_mouse(pane, x, y, MouseAction::Release, Some(button));
            self.ui_mut().drag = None;
        }
    }

    /// Whether Jump anywhere or a question is open over the panes: then
    /// no pointer event reaches a pane's program.
    pub(super) fn overlay_open(&self) -> bool {
        self.workspace.win().jump.is_some()
            || self.workspace.win().share.is_some()
            || self.workspace.win().ssh_card.is_some()
            || self.workspace.machine_settings.relay_warning.is_some()
            || self.workspace.connect_here()
            || self.workspace.win().prompt.is_some()
            || self.workspace.win().new_tab_menu.is_some()
            || self.workspace.win().pane_menu.is_some()
            || self.workspace.win().dropdown.is_some()
            || matches!(self.workspace.section_menu(), crate::model::workspace::SectionMenu::Open { .. })
            || self.workspace.win().switcher.is_some()
            || self.workspace.git_over().is_some()
    }

    /// A key while the branch switcher is open.
    fn switcher_key(&mut self, key: Option<&str>, text: &str) {
        match key {
            Some("escape") => self.workspace.win_mut().switcher = None,
            Some("enter") => {
                if let Err(why) = self.workspace.switcher_pick(None) {
                    self.workspace.say(why);
                }
            }
            Some("up") => self.workspace.win_mut().switcher.as_mut().map_or((), |s| s.step(-1)),
            Some("down") => self.workspace.win_mut().switcher.as_mut().map_or((), |s| s.step(1)),
            Some("backspace") => self.workspace.win_mut().switcher.as_mut().map_or((), |s| s.backspace()),
            Some("tab") => {}
            _ => self.workspace.win_mut().switcher.as_mut().map_or((), |s| s.type_text(text)),
        }
    }

    /// The focused pane, while an input method composes in it.
    fn composing(&self) -> bool {
        self.workspace.layout.focused().and_then(|p| self.workspace.panes.get(&p)).is_some_and(|p| p.marked.is_some())
    }

    pub(super) fn key(&mut self, press: KeyPress) {
        // When it was pressed: its event's arrival (winit gives no OS timestamp).
        let at = Instant::now();
        self.active();
        if press.action != KeyAction::Release {
            self.modifiers.pressed(press.code);
        }
        // Escape puts a lifted tab or pane back, and
        // reaches nothing else.
        if press.action == KeyAction::Press && press.chord_key() == Some("escape") && self.cancel_drag() {
            return;
        }
        if self.workspace.win().prompt.is_some() {
            if press.action == KeyAction::Release {
                return;
            }
            self.redraw();
            match press.chord_key() {
                Some("enter") => self.workspace.answer(true),
                Some("escape") => self.workspace.answer(false),
                _ => {}
            }
            return;
        }
        // Jump anywhere, and the settings form's field, have the keyboard
        // while they're open: nothing reaches a program.
        if self.workspace.win().jump.is_some() {
            self.jump_key(&press);
            return;
        }
        // So has the new-tab menu.
        if self.workspace.win().new_tab_menu.is_some() {
            self.new_tab_menu_key(&press);
            return;
        }
        // And the pane menu.
        if self.workspace.win().pane_menu.is_some() {
            self.pane_menu_key(&press);
            return;
        }
        // And the settings tab's drop-down list, or the git
        // menu or its picker.
        if self.menu_key(&press) {
            return;
        }
        // And the Share dialog: Escape closes it, or refuses
        // the join it asks about; nothing typed answers anything, and
        // nothing reaches a program while it's open.
        if self.workspace.win().share.is_some() {
            if press.action == KeyAction::Release {
                return;
            }
            if press.chord_key() == Some("escape") {
                self.workspace.share_escape();
                self.redraw();
            }
            return;
        }
        // And the warning that a machine's relay stays on: Escape or Enter
        // keeps it on.
        if self.workspace.machine_settings.relay_warning.is_some() {
            if press.action != KeyAction::Release && matches!(press.chord_key(), Some("escape" | "enter")) {
                self.workspace.keep_relay_on();
                self.redraw();
            }
            return;
        }
        // And the SSH address card, but for a paste.
        if self.workspace.win().ssh_card.is_some() {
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
            return;
        }
        // And Add a machine's card.
        if self.workspace.connect_here() {
            self.connect_key(&press);
            return;
        }
        // The chat composer, while it has the keyboard.
        if self.chat_took_key(&press) {
            return;
        }
        if self.ui().field.is_some() && press.action != KeyAction::Release {
            let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
            let bound = bound.and_then(|c| find_command(c, Some(FindPlace::Viewer)));
            if bound.is_none() || matches!(bound, Some(Command::Paste | Command::ViewerFind | Command::ViewerFindNext))
            {
                self.app_keys.insert(press.code);
                match bound {
                    Some(Command::Paste) => {
                        let _ = self.paste_into_field();
                    }
                    Some(Command::ViewerFind | Command::ViewerFindNext) => self.field_enter(),
                    _ => self.text_field_key(&press),
                }
                return;
            }
            self.ui_mut().field = None;
        }
        if self.font_field.is_some() && self.workspace.settings_shown() && press.action != KeyAction::Release {
            let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
            if bound.is_none() || bound == Some(Command::Paste) {
                // The field's keys never reach a program, released either.
                self.app_keys.insert(press.code);
                if bound == Some(Command::Paste) {
                    let _ = self.paste_into_field();
                } else {
                    self.field_key(&press);
                }
                return;
            }
            self.font_field = None;
        }
        if self.find_key(&press) {
            return;
        }
        if self.input_box_key(&press) {
            return;
        }
        // A Machines card's field, or its question: the
        // field's keys never reach a program; the app's own chords still
        // run, putting the field back. Shown elsewhere, the field lets go.
        if self.workspace.machine_settings.typing.is_some() && !self.workspace.settings_shown() {
            self.workspace.leave_card_field();
        }
        if self.workspace.machine_settings_keys() && press.action != KeyAction::Release {
            let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
            if bound.is_none() || bound == Some(Command::Paste) {
                self.app_keys.insert(press.code);
                self.redraw();
                if bound == Some(Command::Paste) {
                    if self.workspace.machine_settings.typing.is_some() {
                        let _ = self.paste_into_field();
                    }
                } else {
                    let plain = press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead;
                    let text = if plain { press.text.clone() } else { String::new() };
                    self.workspace.card_key(press.chord_key(), &text);
                }
                return;
            }
            self.workspace.leave_card_field();
        }
        // The branch switcher, and a focused changes view: their
        // keys never reach a program; the app's own chords still run.
        // A focused history tab: the arrows, the page keys,
        // Home and End scroll it; nothing reaches a program.
        if press.action != KeyAction::Release
            && self.workspace.win().switcher.is_none()
            && let Some(pane) = self.workspace.layout.focused().filter(|p| self.workspace.history.contains_key(p))
        {
            let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
            if bound.is_none() {
                self.app_keys.insert(press.code);
                let most = self.ui().scene.history_most.iter().find(|(p, _)| *p == pane).map_or(0, |(_, m)| *m);
                if self.workspace.history_key(press.chord_key(), most) {
                    self.redraw();
                }
                return;
            }
        }
        // A focused worktrees tab's keys are its own.
        if self.worktrees_took_key(&press) {
            return;
        }
        if press.action != KeyAction::Release
            && (self.workspace.win().switcher.is_some()
                || self.workspace.layout.focused().is_some_and(|p| self.workspace.changes.contains_key(&p)))
        {
            let bound = press.chord(self.platform).and_then(|c| self.workspace.keymap.app_command(&c));
            // A paste goes into the switcher's filter, or the commit
            // message being written, never the terminal behind.
            if bound == Some(Command::Paste) && self.workspace.git_field_open() {
                self.app_keys.insert(press.code);
                if let Err(why) = self.paste_into_field() {
                    self.workspace.say(why);
                }
                self.redraw();
                return;
            }
            if bound.is_none() {
                self.app_keys.insert(press.code);
                self.redraw();
                let plain = press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead;
                let text = if plain { press.text.clone() } else { String::new() };
                if self.workspace.win().switcher.is_some() {
                    self.switcher_key(press.chord_key(), &text);
                } else {
                    self.workspace.view_key(press.chord_key(), &text);
                }
                return;
            }
            self.workspace.win_mut().switcher = None;
        }
        // While the voice reads, Escape stops it and reaches no program,
        // whichever pane has the focus; anything open over
        // the panes has taken its Escape above. Once it is silent Escape
        // is the program's again.
        if press.action == KeyAction::Press
            && press.chord_key() == Some("escape")
            && press.chord(self.platform).is_none_or(|c| !(c.cmd || c.ctrl || c.alt || c.shift))
            && self.workspace.stop_echo()
        {
            self.app_keys.insert(press.code);
            self.redraw();
            return;
        }
        if press.action == KeyAction::Release {
            // A key the app took never reaches the program, released either.
            if !self.app_keys.remove(&press.code) {
                self.encode_and_send(&press, at);
            }
            return;
        }
        // A new press decides anew whose the key is (a release the OS
        // never delivered leaves no stale claim).
        if press.action == KeyAction::Press {
            self.app_keys.remove(&press.code);
        }
        let chord = press.chord(self.platform);
        // What a text key sends (`{ send = "…" }`); nothing for any other.
        let args = chord.as_ref().map(|c| self.workspace.keymap.args(c)).unwrap_or_default();
        let command = chord
            .as_ref()
            .and_then(|c| self.workspace.keymap.command(c))
            // Find's keys find in what has the focus, and
            // are a program's where nothing is found in.
            .and_then(|c| self.workspace.command_here(c))
            // Keys for the program are only a terminal's: in a viewer they
            // are its keys, as if unbound.
            .filter(|c| !c.for_program() || self.workspace.terminal_focused());
        // A held key's repeats, and its release, go to whichever side got
        // its press, whatever was pressed or let go meanwhile (Super
        // pressed while B repeats for a program: B's repeats stop, and its
        // release still reaches the program).
        if press.action == KeyAction::Repeat {
            if self.app_keys.contains(&press.code) {
                // A held key repeats only commands that make sense again (not a paste).
                if let Some(command) = command.filter(|c| c.repeats()) {
                    let _ = self.run_command(command, &args);
                }
                return;
            }
            if command.is_some() || press.is_app_key() {
                return;
            }
        }
        if let Some(command) = command {
            self.app_keys.insert(press.code);
            let _ = self.run_command(command, &args);
            return;
        }
        // A viewer has no program: its keys scroll it.
        if let Some((pane, _)) = self.workspace.shown_viewer() {
            self.viewer_key(pane, &press);
            return;
        }
        // Nor has the settings tab: its keys scroll its App section, as a
        // viewer's do.
        if self.workspace.app_settings_shown() {
            self.settings_key(&press);
            return;
        }
        // A ⌘ key with no binding does nothing, and off the Mac
        // neither does a Super key, which no binding uses: neither ever becomes
        // terminal input. On Linux and Windows `cmd` is Ctrl+Shift, which
        // programs use too (Ctrl+Shift+Left, Ctrl+Shift+F5), so there only a
        // bound chord is the app's.
        if press.is_app_key() {
            self.app_keys.insert(press.code);
            self.redraw();
            return;
        }
        // While an input method composes, its keys are its own.
        if self.composing() {
            self.redraw();
            return;
        }
        if !self.encode_and_send(&press, at) {
            self.redraw();
        }
    }

    /// Encode `press` in the focused pane's modes and send it, while it
    /// drives. Whether anything was sent.
    fn encode_and_send(&mut self, press: &KeyPress, at: Instant) -> bool {
        let Some(pane) = self.workspace.layout.focused() else { return false };
        let bytes = self.encode_key(pane, press);
        if bytes.is_empty() {
            return false;
        }
        match self.workspace.type_bytes(bytes) {
            Some(pane) => {
                self.sent_input(pane, at);
                true
            }
            None => false,
        }
    }

    /// `press` encoded in `pane`'s program's modes: nothing if there's no
    /// such pane, or the key sends nothing there.
    pub(super) fn encode_key(&mut self, pane: PaneId, press: &KeyPress) -> Vec<u8> {
        let Some(p) = self.workspace.panes.get(&pane) else { return Vec::new() };
        self.key_encoder.set_modes_from(&p.screen);
        self.key_encoder.set_option_as_alt(input::vt_option_as_alt(self.settings.option_as_alt));
        let event = press.event(self.platform, self.settings.option_as_alt, false);
        self.key_encoder.encode(&event).unwrap_or_default()
    }
}
