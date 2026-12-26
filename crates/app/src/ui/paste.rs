//! The clipboard: a selection copied, a paste read on a thread of
//! its own and sent to a program or a field, and what programs wrote to
//! the clipboard put there. Its own module as everything that crosses it.

use super::App;
use super::event_loop::send;
use super::user_event::{PasteTo, UserEvent};
use std::time::Instant;

impl App {
    /// ⌘C: the focused pane's selection onto the clipboard, as plain
    /// text; nothing without a selection.
    pub(super) fn copy(&mut self) -> Result<(), String> {
        let selected = if self.workspace.snippet_form_shown() {
            self.form_selection()
        } else if self.workspace.quick_action_form_shown() {
            self.quick_action_label_selection()
        } else {
            self.workspace.selection_text()
        };
        let Some(text) = selected else { return Ok(()) };
        self.clipboard.as_ref().map_err(|why| why.clone())?.write(&text)
    }

    /// ⌘V: the clipboard into the focused pane's program, as a paste the
    /// program's modes encode (bracketed when it asks), as keys go (D26): while
    /// driving, or as the first key when nobody drives; into a pane someone
    /// else drives it goes nowhere, and the pane says so. The text arrives as
    /// [`UserEvent::Paste`].
    pub(super) fn paste(&mut self) -> Result<(), String> {
        if self.workspace.win().panel.focused() {
            return Err("Use the paste shortcut in the repository field".into());
        }
        // The branch switcher's filter, or a commit message, takes it first.
        if self.workspace.git_field_open() {
            return self.paste_into_field();
        }
        if let Some(to) = self.form_paste().or_else(|| self.quick_action_form_paste()) {
            return self.read_for_app(to);
        }
        if let Some((pane, v)) = self.workspace.shown_viewer() {
            if !v.is_editable() {
                return Err("this file is read-only".into());
            }
            return self.read_for_app(PasteTo::Viewer(pane));
        }
        let Some(pane) = self.workspace.layout.focused() else { return Err("there's no pane to paste into".into()) };
        if !self.workspace.takes_typing(pane) {
            // As a key while watching: it goes nowhere, said.
            self.workspace.say_keys_go_nowhere(pane);
            return Ok(());
        }
        // One paste at a time: the clipboard read, then its pieces.
        if self.paste_reading || self.workspace.is_pasting() {
            return Err("a paste is still being sent".into());
        }
        self.read_clipboard(PasteTo::Pane(pane))
    }

    /// ⌘V into the chat panel's composer: the whole clipboard, its line
    /// breaks kept.
    pub(super) fn paste_into_chat(&mut self) -> Result<(), String> {
        self.read_for_app(PasteTo::Chat)
    }

    /// ⌘V into Jump anywhere's query or the settings form's field: the
    /// clipboard's first line.
    pub(super) fn paste_into_field(&mut self) -> Result<(), String> {
        self.read_for_app(PasteTo::Field)
    }

    fn panel_window_active(&self) -> bool {
        let win = self.workspace.win();
        win.window_shown && win.window_focused && !self.ui().occluded && !self.overlay_open()
    }

    pub(super) fn paste_repository(&mut self) {
        if !self.panel_window_active() {
            return;
        }
        let Some(revision) = self.workspace.win_mut().panel.request_paste() else { return };
        let to = PasteTo::Repository(self.workspace.layout.current(), revision);
        if self.paste_reading || self.read_clipboard(to).is_err() {
            self.workspace.win_mut().panel.finish_paste(revision, None);
            self.redraw();
        }
    }

    /// Read the clipboard for something of the app's own: one paste at a time.
    fn read_for_app(&mut self, to: PasteTo) -> Result<(), String> {
        if self.paste_reading {
            return Err("a paste is still being read".into());
        }
        self.read_clipboard(to)
    }

    fn read_clipboard(&mut self, to: PasteTo) -> Result<(), String> {
        let clipboard = self.clipboard.as_ref().map_err(|why| why.clone())?;
        let proxy = self.proxy.clone();
        clipboard.read(move |text| {
            send(&proxy, UserEvent::Paste { to, text });
        })?;
        self.paste_reading = true;
        self.workspace.set_paste_reading(true);
        Ok(())
    }

    pub(super) fn pasted(&mut self, to: PasteTo, text: Result<String, String>) {
        self.paste_reading = false;
        self.workspace.set_paste_reading(false);
        match (to, text) {
            (PasteTo::Repository(window, revision), result) => {
                let back = self.ui_current;
                self.enter_window(window);
                if self.ui_current == window && self.panel_window_active() {
                    self.workspace.win_mut().panel.finish_paste(revision, result.ok().as_deref());
                    self.redraw_in(window);
                }
                self.enter_window(back);
            }
            (_, Err(why)) => {
                self.workspace.say(why);
                self.redraw();
            }
            (PasteTo::Pane(pane), Ok(text)) => self.paste_into_pane(pane, &text),
            (PasteTo::Chat, Ok(text)) => {
                self.workspace.chat_paste(&text);
                self.redraw();
            }
            (PasteTo::Viewer(pane), Ok(text)) => self.paste_into_viewer(pane, &text),
            (PasteTo::Snippet { draft, field }, Ok(text)) => self.paste_into_snippet(draft, field, &text),
            (PasteTo::QuickAction { draft }, Ok(text)) => self.paste_into_quick_action(draft, &text),
            (PasteTo::Field, Ok(text)) => self.paste_into_open_field(&text),
        }
    }

    fn paste_into_pane(&mut self, pane: crate::model::layout::PaneId, text: &str) {
        let Some(bytes) = self.workspace.panes.get(&pane).map(|p| p.screen.encode_paste(text)) else { return };
        // In pieces: no one input bigger than the daemon passes on whole.
        if self.workspace.paste_to(pane, bytes) {
            self.sent_input(pane, Instant::now());
        }
        self.redraw();
    }

    fn paste_into_viewer(&mut self, pane: crate::model::layout::PaneId, text: &str) {
        if let Some(v) = self.workspace.viewers.get_mut(&pane) {
            v.edit(|e| e.paste(text));
        }
        self.workspace.maybe_highlight_viewer(pane);
        self.redraw();
    }

    fn paste_into_open_field(&mut self, text: &str) {
        let line = text.lines().next().unwrap_or_default().to_string();
        let recent = self.workspace.recent.clone();
        if let Some(jump) = self.workspace.win_mut().jump.as_mut() {
            jump.type_text(&line, &recent);
        } else if self.workspace.win().ssh_card.is_some() {
            self.workspace.ssh_card_type(line.trim());
        } else if let Some(field) = self.ui_mut().field.as_mut() {
            let room = 128usize.saturating_sub(field.text.chars().count());
            field.text.extend(line.chars().filter(|c| !c.is_control()).take(room));
        } else if let Some(pane) = self.workspace.finding_in() {
            self.type_in_find(pane, &line);
        } else if let Some(field) = self.font_field.as_mut() {
            let room = 128usize.saturating_sub(field.chars().count());
            field.extend(line.chars().filter(|c| !c.is_control()).take(room));
        } else if self.workspace.machine_settings.typing.is_some() {
            self.workspace.type_card_text(&line);
        } else if self.workspace.git_field_open() {
            self.workspace.paste_into_git_field(&line);
        } else if self.connect_field_open() {
            // A key pasted with its newline is one line, whole.
            self.workspace.connect.type_text(text.trim());
        }
        self.redraw();
    }

    /// Put what programs wrote to the clipboard there.
    /// At most one write a display refresh, the latest: a program writing
    /// the clipboard in a loop costs the clipboard nothing more.
    pub(super) fn take_copies(&mut self) {
        for p in self.workspace.panes.values_mut() {
            if let Some(text) = p.copied.pop() {
                self.copy_pending = Some(text);
            }
            p.copied.clear();
        }
        if self.copy_pending.is_none() {
            return;
        }
        let now = Instant::now();
        if let Some(at) = self.last_copy.map(|t| t + self.refresh).filter(|t| *t > now) {
            self.copy_due = Some(at);
            return;
        }
        self.copy_due = None;
        self.last_copy = Some(now);
        if let (Some(text), Ok(clipboard)) = (self.copy_pending.take(), &self.clipboard)
            && let Err(why) = clipboard.write(&text)
        {
            eprintln!("yori-app: {why}");
        }
    }
}
