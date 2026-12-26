//! A field of the snippets' form: text in the terminal's font, a character a
//! cell, with its selections, its caret and what an input method composes.

use super::{FieldDrawn, Hit};
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::snippets::{Extent, Field, Input};
use crate::model::viewer::shown_lines;
use crate::ui::canvas::Canvas;
use crate::ui::scene::{self, Item, Target, baseline};
use crate::ui::text::Face;

/// From the box's edge to its text.
const IN: (f32, f32) = (12.0, 8.0);
/// The clip of a field scrolled out of the page.
const NOWHERE: Rect = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };

/// How a field is drawn.
pub(super) struct Look {
    /// Which it is.
    pub field: Field,
    /// Its name, as a hit's label says it.
    pub label: Shown,
    /// Whether it has the keys.
    pub focused: bool,
    /// How many lines it is high.
    pub lines: usize,
}

/// `input` as `look` says, `at.w` wide from `at`'s top: where it ends.
pub(super) fn draw(c: &mut Canvas, input: &Input, look: Look, at: Rect) -> f32 {
    let ui = c.ui();
    let (cell_w, cell_h) = c.look.cell;
    let whole = Rect { h: look.lines as f32 * cell_h + 2.0 * IN.1, ..at };
    c.s.boxed(whole, ui.field, if look.focused { ui.accent } else { ui.dialog_border }, 1.0, 10.0);
    let text = whole.inset(IN.1, IN.0, IN.1, IN.0);
    // A column kept for the caret after the last character.
    let columns = ((text.w / cell_w).floor() as usize).max(1);
    let room = Extent { lines: look.lines, columns };
    c.s.snippet_fields.push(FieldDrawn { field: look.field, text, room });
    c.s.hit_area(whole, Target::Snippets(Hit::Field(look.field)), look.label);
    let page = c.s.clip_now();
    let clip = Rect { x: text.x - 1.0, w: text.w + 2.0, ..text };
    c.s.items.push(Item::Clip(Some(page.map_or(clip, |page| scene::clip(clip, page).unwrap_or(NOWHERE)))));
    let from = input.scrolled_in(room);
    let origin = (text.x - from.columns as f32 * cell_w, text.y - from.lines as f32 * cell_h);
    lines(c, input, origin, from.lines..from.lines + look.lines);
    if look.focused {
        caret(c, input, origin);
    }
    c.s.items.push(Item::Clip(page));
    whole.bottom()
}

/// The `shown` lines, each over what is selected of it; line and column 0 at
/// `origin`.
fn lines(c: &mut Canvas, input: &Input, origin: (f32, f32), shown: std::ops::Range<usize>) {
    let (cell_w, cell_h) = c.look.cell;
    let size = c.look.mono_size;
    let spacing = cell_w - c.fonts.measure(Face::Mono, size, "M");
    let (text, _) = shown_lines(&input.editor.text());
    for (i, line) in text.into_iter().enumerate().skip(shown.start).take(shown.len()) {
        let y = origin.1 + i as f32 * cell_h;
        for (from, to) in input.editor.selection_spans_on_line(i) {
            let selected = Rect::new(origin.0 + from as f32 * cell_w, y, (to - from) as f32 * cell_w, cell_h);
            c.s.rect(selected, c.look.theme.look.selection, 0.0);
        }
        let baseline = baseline(c.fonts, Face::Mono, size, y, cell_h);
        let (face, colour) = (Face::Mono, c.ui().text);
        c.s.items.push(Item::Text {
            x: origin.0,
            baseline,
            face,
            size,
            spacing,
            colour,
            text: c.look.show(Theirs::typed(line)),
        });
    }
}

/// The carets, and what an input method composes at the first, over the
/// text it would go into. The input method is told where that is.
fn caret(c: &mut Canvas, input: &Input, origin: (f32, f32)) {
    let (cell_w, cell_h) = c.look.cell;
    for (line, column, is_primary) in input.editor.carets_visual() {
        let at = Rect::new(origin.0 + column as f32 * cell_w, origin.1 + line as f32 * cell_h, 1.5, cell_h);
        if c.look.focused {
            c.s.rect(at, c.ui().accent, 0.0);
        }
        if !is_primary {
            continue;
        }
        c.s.cursor = Some(at);
        let Some(marked) = &input.editor.marked else { continue };
        let size = c.look.mono_size;
        let composing = Rect { w: c.fonts.measure(Face::Mono, size, marked), ..at };
        c.s.rect(composing, c.ui().field, 0.0);
        let baseline = baseline(c.fonts, Face::Mono, size, at.y, cell_h);
        let (face, colour, text) = (Face::Mono, c.ui().text, c.look.show(Theirs::typed(marked)));
        c.s.items.push(Item::Text { x: at.x, baseline, face, size, spacing: 0.0, colour, text });
        c.s.rect(Rect { y: at.bottom() - 1.5, h: 1.5, ..composing }, c.ui().accent, 0.0);
    }
}
