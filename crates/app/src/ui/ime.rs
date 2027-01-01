//! Input methods: composition drawn at the cursor, text committed,
//! and the input method kept to the pane that can use it. Its own module as
//! the other way text reaches a program.

use super::App;
use crate::model::layout::PaneId;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Source {
    Native,
    Automation,
}

/// What an input method says, from winit or from `input`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeEvent {
    /// The text being composed (empty: the composition ended unused).
    Preedit(String),
    /// Text to send, the composition done.
    Commit(String),
}

impl App {
    /// What an input method said: composition is drawn at the
    /// cursor and never sent; committed text is sent once, as typed, as
    /// keys go (D26): while the pane drives, or as the first key when
    /// nobody does; a pane someone else drives shows no marked text, and
    /// its commit goes nowhere, said as a key's is.
    pub(super) fn ime(&mut self, source: Source, event: ImeEvent) {
        let at = Instant::now();
        self.active();
        // What an input method composes is typed with key presses it keeps
        // from the window; an empty composition may be the system's own.
        let typed = !matches!(&event, ImeEvent::Preedit(text) if text.is_empty());
        self.redraw();
        if self.layout_captures() || !self.panel_ime(source, &event) {
            self.ime_outside_panel(event, at);
        }
        if typed {
            self.note_use(source);
        }
    }

    pub(super) fn replace_ime_producer(&mut self, next: &winit::window::Window) {
        if self.ui_mut().panel_composition.retire_native() && !self.workspace.win().panel.focused() {
            self.ime_outside_panel(ImeEvent::Preedit(String::new()), Instant::now());
        }
        let ui = self.ui_mut();
        ui.ime_area = None;
        if let Some(wanted) = ui.ime_allowed {
            next.set_ime_allowed(wanted);
        }
    }

    pub(super) fn ime_disabled(&mut self) {
        // A permission callback can precede buffered input. Clear the display
        // without treating it as an empty preedit from the input method.
        if self.ui_mut().panel_composition.clear_native_mark() && !self.workspace.win().panel.focused() {
            self.redraw();
            self.ime_outside_panel(ImeEvent::Preedit(String::new()), Instant::now());
        }
    }

    fn ime_outside_panel(&mut self, event: ImeEvent, at: Instant) {
        // Into Jump anywhere's query, or the settings form's field.
        let recent = self.workspace.recent.clone();
        if let Some(jump) = self.workspace.win_mut().jump.as_mut() {
            match event {
                ImeEvent::Preedit(text) => jump.marked = (!text.is_empty()).then_some(text),
                ImeEvent::Commit(text) => {
                    jump.marked = None;
                    jump.type_text(&text, &recent);
                }
            }
            return;
        }
        // Nothing typed reaches an overlay that takes none, or anything under it.
        if self.layout_captures() || self.workspace.typing_held_off() {
            return;
        }
        if self.workspace.win().ssh_card.is_some() {
            if let ImeEvent::Commit(text) = event {
                self.workspace.ssh_card_type(&text);
            }
            return;
        }
        if self.find_ime(&event) {
            return;
        }
        if let Some(pane) = self.workspace.keyboard_pane().filter(|p| self.workspace.browsers.contains(*p)) {
            if let ImeEvent::Commit(text) = event {
                self.paste_into_browser(pane, text);
            }
            return;
        }
        self.ime_to_field_or_pane(event, at);
    }

    fn ime_to_field_or_pane(&mut self, event: ImeEvent, at: Instant) {
        if self.ime_into_window_field(&event) {
            return;
        }
        if self.workspace.snippet_form_shown() {
            self.ime_into_snippet(event);
            return;
        }
        if self.quick_actions_ime(&event) {
            return;
        }
        if let (Some(field), true) = (self.font_field.as_mut(), self.workspace.settings_shown()) {
            commit_into(field, event);
            return;
        }
        if self.workspace.machine_settings.typing.is_some() && self.workspace.settings_shown() {
            if let ImeEvent::Commit(text) = event {
                self.workspace.type_card_text(&text);
            }
            return;
        }
        if self.workspace.connect_here() {
            if let ImeEvent::Commit(text) = event {
                self.workspace.connect.type_text(&text);
            }
            return;
        }
        self.ime_to_pane(event, at);
    }

    fn ime_into_window_field(&mut self, event: &ImeEvent) -> bool {
        let Some(field) = self.ui_mut().field.as_mut() else { return false };
        if let ImeEvent::Commit(text) = event {
            field.text.insert(text);
        }
        true
    }

    fn ime_to_pane(&mut self, event: ImeEvent, at: Instant) {
        let Some(pane) = self.workspace.keyboard_pane() else { return };
        if self.ime_into_viewer(pane, &event) {
            return;
        }
        let types = self.workspace.takes_typing(pane);
        let Some(p) = self.workspace.panes.get_mut(&pane) else { return };
        match event {
            ImeEvent::Preedit(text) => p.marked = (types && !text.is_empty()).then_some(text),
            ImeEvent::Commit(text) => {
                p.marked = None;
                if !text.is_empty() && self.workspace.type_bytes(text.into_bytes()).is_some() {
                    self.sent_input(pane, at);
                }
            }
        }
    }

    fn editing_field(&self) -> bool {
        self.workspace.win().panel.focused()
            || self.workspace.win().jump.is_some()
            || self.ui().field.is_some()
            || self.workspace.snippet_form_shown()
            || self.workspace.quick_action_field_shown()
            || (self.font_field.is_some() && self.workspace.settings_shown())
            || (self.workspace.machine_settings.typing.is_some() && self.workspace.settings_shown())
            || self.connect_field_open()
    }

    /// Drop what is being composed in any terminal but the one `composing`
    /// shows. Whether there was any.
    fn clear_stale_marked(&mut self, composing: Option<PaneId>) -> bool {
        let composing = composing.and_then(|pane| self.workspace.panes.name_of(pane));
        let others = self.workspace.panes.iter_mut().filter(|(name, _)| Some(**name) != composing);
        others.fold(false, |stale, (_, pane)| pane.marked.take().is_some() || stale)
    }

    /// Keep the input method to the pane that can use it: it's on
    /// only while the focused pane drives. A composition left in a pane
    /// that lost the focus, or stopped driving, is dropped (it would
    /// otherwise keep that pane's keys from the program), and the input
    /// method is reset, so it forgets it too.
    pub(super) fn sync_ime(&mut self) {
        let (focused, field) = if self.layout_captures() {
            (None, self.workspace.win().jump.is_some())
        } else {
            (self.workspace.keyboard_pane(), self.editing_field())
        };
        let drives =
            focused.and_then(|p| self.workspace.panes.get(&p)).is_some_and(|p| p.is_driving() && p.status.takes_keys());
        let edits_file = self.focused_edits_file(focused);
        let wanted = field || drives || edits_file;
        let mut stale =
            self.clear_stale_viewer_marked(focused, edits_file && !field) | self.clear_stale_snippet_marked();
        stale |= self.clear_stale_marked(focused.filter(|_| drives && !field));
        self.allow_ime(wanted, stale);
    }

    fn allow_ime(&mut self, wanted: bool, stale: bool) {
        let Some(s) = &self.ui().surface else { return };
        if stale || self.ui().ime_allowed != Some(wanted) {
            if stale && self.ui().ime_allowed == Some(true) {
                // Off and on again: the input method drops what it composed.
                s.window.set_ime_allowed(false);
            }
            s.window.set_ime_allowed(wanted);
            self.ui_mut().ime_allowed = Some(wanted);
            // A new input context: give it the cursor's place again.
            self.ui_mut().ime_area = None;
            self.redraw();
        }
    }

    /// Have the input method forget what it composes: the field it was for
    /// has given the keys up to another.
    pub(super) fn reset_ime(&mut self) {
        let Some(s) = &self.ui().surface else { return };
        if self.ui().ime_allowed == Some(true) {
            s.window.set_ime_allowed(false);
            s.window.set_ime_allowed(true);
            self.ui_mut().ime_area = None;
        }
    }

    /// A composition left in the snippets' form once it hasn't the keys:
    /// whether there was one. Events in another window never touch it.
    fn clear_stale_snippet_marked(&mut self) -> bool {
        if !self.workspace.has_settings(self.ui_current) {
            return false;
        }
        let shown = self.workspace.snippet_form_shown() && self.workspace.win().jump.is_none();
        !shown && self.workspace.snippets.draft.as_mut().is_some_and(crate::model::snippets::Draft::stop_composing)
    }

    fn ime_into_viewer(&mut self, pane: crate::model::layout::PaneId, event: &ImeEvent) -> bool {
        let Some(v) = self.workspace.viewers.get_mut(&pane).filter(|v| v.is_editable()) else {
            return false;
        };
        match event {
            ImeEvent::Preedit(text) => {
                if let Some(ed) = v.editor.as_mut() {
                    ed.marked = (!text.is_empty()).then_some(text.clone());
                }
            }
            ImeEvent::Commit(text) => {
                if let Some(ed) = v.editor.as_mut() {
                    ed.marked = None;
                }
                if !text.is_empty() {
                    v.edit(|e| e.insert_text(text));
                    self.workspace.maybe_highlight_viewer(pane);
                }
            }
        }
        true
    }

    fn focused_edits_file(&self, focused: Option<crate::model::layout::PaneId>) -> bool {
        focused.and_then(|p| self.workspace.viewers.get(&p)).is_some_and(|v| v.is_editable())
    }

    fn clear_stale_viewer_marked(&mut self, focused: Option<crate::model::layout::PaneId>, allow: bool) -> bool {
        let mut stale = false;
        for (id, v) in self.workspace.viewers.iter_mut() {
            if v.marked().is_some()
                && (Some(*id) != focused || !allow)
                && let Some(ed) = v.editor.as_mut()
            {
                ed.marked = None;
                stale = true;
            }
        }
        stale
    }
}

/// What an input method commits, at the end of `field`: a field of one short
/// line.
fn commit_into(field: &mut String, event: ImeEvent) {
    const MOST: usize = 128;
    if let ImeEvent::Commit(text) = event {
        let room = MOST.saturating_sub(field.chars().count());
        field.extend(text.chars().filter(|c| !c.is_control()).take(room));
    }
}
