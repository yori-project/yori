//! A pane's input box, drawn: over the foot of its terminal, the pane's
//! width less a margin, in the dialog's colours with an accent border
//! while it has the keys; its text in the terminal's font, wrapped, at
//! most six lines shown (those around the caret), and while empty what it
//! does.

use crate::model::layout::Rect;
use crate::model::pane::Pane;
use crate::ui::line_ranges::line_ranges;
use crate::ui::scene::{Item, Look, Scene, Target, baseline};
use crate::ui::text::{Face, Fonts};

/// The most lines of its text shown at once.
const LINES: usize = 6;
/// Between the box and the terminal's edges.
const MARGIN: f32 = 8.0;
/// Between the box's edge and its text.
const PADDING: f32 = 10.0;

/// What the box says while empty.
const EMPTY: &str = "Write here: ↵ sends it whole · ⇧↵ new line";

/// A pane's terminal, as the box is drawn over it.
pub struct Under<'a> {
    /// The pane.
    pub pane: &'a Pane,
    /// Its terminal's area.
    pub inner: Rect,
    /// The pane has the focus, so the box has the keys.
    pub focused: bool,
}

/// The input box of `under`'s pane, while open, over the foot of its terminal.
pub fn draw_box(s: &mut Scene, look: &Look, fonts: &mut Fonts, under: Under) {
    let Under { pane, inner, focused } = under;
    if !pane.input_box.is_open() {
        return;
    }
    let ui = &look.theme.ui;
    let size = look.mono_size;
    let line_h = look.cell.1.max(size * 1.3);
    let width = (inner.w - 2.0 * MARGIN).max(0.0);
    let room = (width - 2.0 * PADDING).max(size);
    let composer = pane.input_box.text();
    let text = composer.text();
    let laid = line_ranges(text, room, |piece| fonts.measure(Face::Mono, size, piece));
    let shown = laid.len().clamp(1, LINES);
    let height = shown as f32 * line_h + 2.0 * PADDING;
    let r = Rect::new(inner.x + MARGIN, inner.bottom() - MARGIN - height, width, height);
    let border = if focused { ui.accent } else { ui.dialog_border };
    s.boxed(r, ui.dialog, border, 1.0, 8.0);
    s.hit_area(r, Target::InputBox(pane.id), "Input box");
    let row = |i: usize| Rect::new(r.x + PADDING, r.y + PADDING + i as f32 * line_h, room, line_h);
    let put = |s: &mut Scene, fonts: &mut Fonts, at: Rect, colour, words: String| {
        let baseline = baseline(fonts, Face::Mono, size, at.y, at.h);
        s.items.push(Item::Text { x: at.x, baseline, face: Face::Mono, size, spacing: 0.0, colour, text: words });
    };
    if text.is_empty() {
        let words = fonts.fit(Face::Mono, size, EMPTY, room);
        put(s, fonts, row(0), ui.label, words);
    }
    let caret = composer.caret();
    let caret_line = laid.iter().rposition(|(start, _)| *start <= caret).unwrap_or(0);
    let first = (caret_line + 1).saturating_sub(LINES).min(laid.len().saturating_sub(LINES));
    for (i, (start, end)) in laid.iter().enumerate().skip(first).take(LINES) {
        let at = row(i - first);
        put(s, fonts, at, ui.text, text[*start..*end].trim_end_matches('\n').to_string());
        if i == caret_line && focused && look.focused && look.blink_on {
            let x = at.x + fonts.measure(Face::Mono, size, &text[*start..caret.min(*end)]);
            s.rect(Rect::new(x.round(), at.y + 2.0, 1.5, line_h - 4.0), ui.accent, 0.0);
        }
    }
}
