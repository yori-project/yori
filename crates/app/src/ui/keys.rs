//! A key press, from the OS or the automation socket: what the window
//! does with it first (an open overlay, the switcher, the keymap), and else
//! the focused pane's program gets it encoded in its modes. Its own module
//! as the keyboard's way to programs.

mod fields;
mod overlays;
mod reset_layout;
mod views;

use super::drag::Drag;
use super::input::KeyPress;
use super::{App, input};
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

    /// While an overlay is open no pointer event reaches a pane's program.
    pub(super) fn overlay_open(&self) -> bool {
        self.dialog_open() || self.menu_open() || self.layout_captures()
    }

    fn dialog_open(&self) -> bool {
        let win = self.workspace.win();
        win.jump.is_some()
            || win.share.is_some()
            || win.ssh_card.is_some()
            || win.agent_picker.is_some()
            || win.setup.is_some()
            || self.workspace.machine_settings.relay_warning.is_some()
            || self.workspace.connect_here()
    }

    fn menu_open(&self) -> bool {
        let win = self.workspace.win();
        win.prompt.is_some()
            || win.new_tab_menu.is_some()
            || win.pane_menu.is_some()
            || self.sidebar_row_menu_open()
            || win.person_card.is_some()
            || win.dropdown.is_some()
            || matches!(self.workspace.section_menu(), crate::model::workspace::SectionMenu::Open { .. })
            || win.switcher.is_some()
            || self.workspace.git_over().is_some()
    }

    /// Whether a menu of one of the sidebar's rows is.
    fn sidebar_row_menu_open(&self) -> bool {
        let win = self.workspace.win();
        win.sidebar_menu.is_some() || win.quick_more.is_some() || win.quick_group.as_ref().is_some_and(|g| g.pinned)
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
        self.workspace.keyboard_pane().and_then(|p| self.workspace.panes.get(&p)).is_some_and(|p| p.marked.is_some())
    }

    /// A key press, taken by the first that wants it: an overlay over the
    /// window, a field with the keyboard, a focused view of the window's
    /// own, a command; else a viewer, the settings tab or the focused
    /// pane's program.
    pub(super) fn key(&mut self, press: KeyPress) {
        self.workspace.machine_settings.setup.acted = true;
        // When it was pressed: its event's arrival (winit gives no OS timestamp).
        let at = Instant::now();
        let was_blinked_off = !self.blink_on(at);
        self.active();
        if was_blinked_off {
            self.redraw();
        }
        if press.action != KeyAction::Release {
            self.modifiers.pressed(press.code);
        }
        if press.action == KeyAction::Press {
            self.key_went_down(&press);
        }
        if self.reset_took_key(&press) || self.window_took_key(&press) {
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
        if !self.command_took_key(&press) {
            self.unbound_key(&press, at);
        }
    }

    /// Whether something of the window's own had `press`, before any command:
    /// an overlay, a field with the keyboard, a view, or the layout's card.
    fn window_took_key(&mut self, press: &KeyPress) -> bool {
        if self.overlay_took_key(press) || self.field_took_key(press) {
            self.release_browser_inputs();
            return true;
        }
        self.view_took_key(press) || self.layout_card_took_key(press)
    }

    /// `press`, new and not a repeat, whoever takes it: text typed answers a
    /// warning about input, and any key press breaks a pending double-click.
    fn key_went_down(&mut self, press: &KeyPress) {
        self.ui_mut().last_click = None;
        if !press.dead && !press.text.is_empty() {
            self.dismiss_input_warning();
        }
    }

    /// `press`, if it is a command's: run, or a held command's repeat
    /// (or one that doesn't repeat) taken.
    fn command_took_key(&mut self, press: &KeyPress) -> bool {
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
                return true;
            }
            if command.is_some() || press.is_app_key() {
                return true;
            }
        }
        let Some(command) = command else { return false };
        self.app_keys.insert(press.code);
        let _ = self.run_command(command, &args);
        true
    }

    /// A press no command takes: a viewer's or the settings tab's keys,
    /// else the focused program's, unless it is the app's or an input
    /// method composes.
    fn unbound_key(&mut self, press: &KeyPress, at: Instant) {
        // A viewer has no program: its keys scroll it.
        if let Some((pane, _)) = self.workspace.shown_viewer() {
            self.viewer_key(pane, press);
            return;
        }
        // Nor has the settings tab: its keys scroll its App section, as a
        // viewer's do.
        if self.workspace.app_settings_shown() {
            self.settings_key(press);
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
        if !self.encode_and_send(press, at) {
            self.redraw();
        }
    }

    /// Encode `press` in the focused pane's modes and send it, while it
    /// drives. Whether anything was sent.
    fn encode_and_send(&mut self, press: &KeyPress, at: Instant) -> bool {
        let Some(pane) = self.workspace.keyboard_pane() else { return false };
        let Some(p) = self.workspace.panes.get(&pane) else { return false };
        self.key_encoder.set_modes_from(&p.screen);
        self.key_encoder.set_option_as_alt(input::vt_option_as_alt(self.settings.option_as_alt));
        let event = press.event(self.platform, self.settings.option_as_alt, false);
        let bytes = self.key_encoder.encode(&event).unwrap_or_default();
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
}
