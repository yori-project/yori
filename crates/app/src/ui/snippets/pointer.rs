//! The pointer in Settings' Snippets section: its rows and buttons, the
//! caret and selection in the form's fields, and the wheel over Command.

use super::{FieldDrawn, Hit};
use crate::model::snippets::{Control, Draft, Field, Start};
use crate::ui::App;
use crate::ui::drag::Drag;
use crate::ui::pane_pointer::double_click;
use crate::ui::scene::Target;
use std::time::Instant;

/// The clicks made in a field, one after another in one place.
#[derive(Debug, Clone, Copy)]
pub(in crate::ui) struct FieldClicks {
    when: Instant,
    field: Field,
    /// The line and column.
    at: (usize, usize),
    /// 1 for a click, 2 for a double, 3 for a triple.
    count: u8,
}

impl App {
    /// A left press on `hit`. What an input method was composing in the form
    /// goes, unless the press is to save it, which says to finish first.
    pub(in crate::ui) fn press_snippets(&mut self, hit: Hit, (x, y): (f32, f32)) {
        if let Some(pane) = self.workspace.settings_tab {
            self.workspace.focus(pane);
        }
        self.workspace.section_menu_left();
        let left = hit != Hit::Save && self.workspace.snippets.draft.as_mut().is_some_and(Draft::stop_composing);
        if left {
            self.reset_ime();
        }
        match hit {
            Hit::New => self.workspace.start_draft(Start::Empty),
            Hit::Row(handle) => {
                if let Some(snippet) = self.workspace.snippets.find(&handle).cloned() {
                    self.workspace.start_draft(Start::Snippet(snippet));
                }
            }
            Hit::Delete(handle) => self.workspace.ask_to_delete_snippet(&handle),
            Hit::Save => self.workspace.save_draft(self.paste_reading),
            Hit::Cancel => self.workspace.cancel_draft(),
            Hit::Field(field) => self.press_snippet_field(field, x, y),
            Hit::NewTab => {
                self.focus_snippet_control(Control::NewTab);
                self.turn_new_tab();
            }
        }
        self.redraw();
    }

    /// A press in `field` puts the caret there and starts selecting; twice
    /// selects the word, three times the line.
    fn press_snippet_field(&mut self, field: Field, x: f32, y: f32) {
        self.focus_snippet_control(Control::Field(field));
        let Some(at) = self.snippet_text_at(field, x, y) else { return };
        let now = Instant::now();
        let again = self
            .snippet_clicks
            .filter(|c| c.field == field && c.at == at && now.duration_since(c.when) < double_click());
        let count = again.map_or(1, |c| c.count % 3 + 1);
        self.snippet_clicks = Some(FieldClicks { when: now, field, at, count });
        let shift = self.modifiers.held.shift;
        self.edit_field(|e| match count {
            1 => e.click(at.0, at.1, shift, false),
            2 => e.double_click(at.0, at.1, false),
            _ => e.triple_click(at.0, false),
        });
        if count == 1 {
            self.ui_mut().drag = Some(Drag::SnippetSelect(field));
        }
    }

    /// The pointer moved to `(x, y)`, selecting in `field`.
    pub(in crate::ui) fn drag_snippet_select(&mut self, field: Field, x: f32, y: f32) {
        let Some((line, column)) = self.snippet_text_at(field, x, y) else { return };
        self.workspace.change_draft(|d| d.input_mut(field).editor.drag_to(line, column));
        self.redraw();
    }

    /// The line and column at `(x, y)` in `field`, as it was last drawn.
    fn snippet_text_at(&self, field: Field, x: f32, y: f32) -> Option<(usize, usize)> {
        let drawn = self.snippet_field(field)?;
        let input = self.workspace.snippets.draft.as_ref()?.input(field);
        let from = input.scrolled();
        let (width, height) = self.cell_there(x, y);
        let line = ((y - drawn.text.y) / height).floor() + from.lines as f32;
        let column = ((x - drawn.text.x) / width).round() + from.columns as f32;
        let line = (line.max(0.0) as usize).min(input.editor.line_count().saturating_sub(1));
        Some((line, column.max(0.0) as usize))
    }

    fn snippet_field(&self, field: Field) -> Option<FieldDrawn> {
        self.ui().scene.snippet_fields.iter().find(|f| f.field == field).copied()
    }

    /// The wheel over Command, by `rows`: whether it scrolled it. At its end
    /// the page scrolls instead.
    pub(in crate::ui) fn scroll_snippet_command(&mut self, x: f32, y: f32, rows: isize) -> bool {
        let over = self.ui().scene.hit(x, y).is_some_and(|h| h.target == Target::Snippets(Hit::Field(Field::Command)));
        if !over {
            return false;
        }
        let draft = self.workspace.snippets.draft.as_mut();
        let moved = draft.is_some_and(|d| d.input_mut(Field::Command).scroll(rows));
        if moved {
            self.redraw();
        }
        moved
    }
}
