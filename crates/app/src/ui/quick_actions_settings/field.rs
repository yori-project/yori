//! A field of one line: what is typed, its selection, and the caret or what an
//! input method is composing.

use super::Hit;
use super::controls::{Shades, hit, set, text};
use crate::model::layout::Rect;
use crate::model::snippets::Input;
use crate::model::theme::Rgba;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::text::Face;

/// A field's height.
pub(super) const HEIGHT: f32 = 34.0;
/// Between a field's edge and its words.
pub(super) const INSET: f32 = 11.0;

/// A field.
pub(super) struct Field<'a> {
    pub input: &'a Input,
    /// What it says while nothing is typed.
    pub placeholder: &'a str,
    /// What it is called.
    pub label: &'a str,
    pub hit: Hit,
    /// Whether the keys go to it.
    pub focused: bool,
    pub face: Face,
    /// More room before its words, for a mark.
    pub before: f32,
}

/// The words in a field: where, how, and from which character on.
struct Words {
    area: Rect,
    set: Type,
    typed: Vec<char>,
    from: usize,
    caret: usize,
}

impl Field<'_> {
    /// Draw it in `at`.
    pub(super) fn draw(self, c: &mut Canvas, at: Rect) {
        let (ui, shades) = (c.ui(), Shades::of(c.ui()));
        let border = if self.focused { ui.focus } else { Rgba::default() };
        c.s.boxed(at, shades.tile, border, 1.0, 9.0);
        let typed: Vec<char> = self.input.editor.text().chars().collect();
        let area = at.inset(0.0, INSET, 0.0, INSET + self.before);
        let caret = caret_of(self.input, typed.len());
        let mut words = Words { area, set: set(c, self.face, 13.0, ui.text), typed, from: 0, caret };
        if self.focused {
            words.from = first_shown(&words.typed, words.caret, words.area.w, |t| c.measure(words.set, t));
            words.selection(c, self.input);
        }
        if words.typed.is_empty() && self.input.editor.marked.is_none() {
            let quiet = set(c, Face::Ui, 13.0, ui.label);
            text(c, area, quiet, self.placeholder);
        } else {
            text(c, area, words.set, &words.between(words.from, words.typed.len()));
        }
        if self.focused {
            words.caret(c, self.input.editor.marked.as_deref());
        }
        hit(c, at, self.hit, self.label);
    }
}

/// The character the caret of `input` is before, of `most`.
fn caret_of(input: &Input, most: usize) -> usize {
    let caret = input.editor.carets_visual().into_iter().find(|(_, _, primary)| *primary);
    caret.map_or(most, |(_, column, _)| column.min(most))
}

/// The first character of `typed` shown in `room`, so the one at `caret` is.
fn first_shown(typed: &[char], caret: usize, room: f32, mut measure: impl FnMut(&str) -> f32) -> usize {
    let mut fits = |from: &usize| measure(&typed[*from..caret].iter().collect::<String>()) <= room - 4.0;
    (0..caret).find(&mut fits).unwrap_or(caret)
}

/// The character of `input` a press lands before, `x` from where its words
/// start in a field with `room` for them.
pub(super) fn column_at(input: &Input, x: f32, room: f32, mut measure: impl FnMut(&str) -> f32) -> usize {
    let typed: Vec<char> = input.editor.text().chars().collect();
    let from = first_shown(&typed, caret_of(input, typed.len()), room, &mut measure);
    let mut off = |to: &usize| (measure(&typed[from..*to].iter().collect::<String>()) - x).abs();
    (from..=typed.len()).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(from)
}

impl Words {
    fn between(&self, from: usize, to: usize) -> String {
        self.typed[from.min(to)..to].iter().collect()
    }

    /// Where the character `at` starts, held in the field.
    fn x_of(&self, c: &mut Canvas, at: usize) -> f32 {
        let before = c.measure(self.set, &self.between(self.from, at.max(self.from)));
        self.area.x + before.min(self.area.w)
    }

    fn selection(&self, c: &mut Canvas, input: &Input) {
        for (from, to) in input.editor.selection_spans_on_line(0) {
            let (left, right) = (self.x_of(c, from), self.x_of(c, to.min(self.typed.len())));
            if right > left {
                let colour = c.look.theme.look.selection;
                c.s.rect(Rect::new(left, self.area.y + 7.0, right - left, self.area.h - 14.0), colour, 3.0);
            }
        }
    }

    fn caret(&self, c: &mut Canvas, composing: Option<&str>) {
        let x = self.x_of(c, self.caret);
        let caret = Rect::new(x, self.area.y + 8.0, 1.5, self.area.h - 16.0);
        c.s.cursor = Some(caret);
        let ui = c.ui();
        if let Some(composing) = composing {
            let width = c.measure(self.set, composing).min(self.area.right() - x);
            c.s.rect(Rect { w: width, ..caret }, Shades::of(ui).tile, 0.0);
            text(c, Rect::new(x, self.area.y, width + 0.5, self.area.h), self.set, composing);
            c.s.rect(Rect::new(x, caret.bottom(), width, 1.5), ui.accent, 0.0);
        } else if c.look.focused && c.look.blink_on {
            c.s.rect(caret, ui.accent, 0.0);
        }
    }
}
