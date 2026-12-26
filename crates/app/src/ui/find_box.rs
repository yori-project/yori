//! A find field's box:
//! the dialog's colours, a magnifier, the words looked for with the caret
//! after them (on the selection's colour while selected), and what it
//! found, "3 of 20", on the right. The viewer's find and a terminal
//! pane's draw it alike.

use super::scene::{Item, Look, Scene, baseline, magnifier};
use super::text::{Face, Fonts};
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;

/// The field's height.
pub(super) const HEIGHT: f32 = 28.0;

/// What a find field shows, and where.
pub(super) struct FindBox<'a> {
    /// The field.
    pub at: Rect,
    /// The words looked for.
    pub words: &'a str,
    /// They are selected: what is typed replaces them.
    pub selected: bool,
    /// What it says while it has no words ("Find in file").
    pub empty: Shown,
    /// What it found ("3 of 20", "no matches"), or nothing.
    pub said: Option<Shown>,
    /// Where what it found ends, on the right.
    pub said_right: f32,
}

/// Draw `field`.
pub(super) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts, field: &FindBox) {
    let (ui, r) = (&look.theme.ui, field.at);
    let size = look.ui_size * 12.0 / 13.0;
    s.boxed(r, ui.dialog, ui.dialog_border, 1.0, 7.0);
    let said_w = field.said.as_ref().map_or(0.0, |said| fonts.measure(Face::Ui, size, said.text()));
    let tb = baseline(fonts, Face::Ui, size, r.y, r.h);
    if let Some(said) = &field.said {
        s.items.push(text(field.said_right - said_w, tb, size, ui.label, said.clone()));
    }
    magnifier(s, r.x + 8.0, r.y + 7.5, 13.0, ui.label);
    let x = r.x + 28.0;
    let room = (field.said_right - said_w - (r.x + 30.0)).max(0.0);
    if field.words.is_empty() {
        s.items.push(text(x, tb, size, ui.label, fonts.fit_shown(Face::Ui, size, field.empty.clone(), room)));
        s.rect(Rect::new(x + 1.0, r.y + 7.0, 1.5, 14.0), ui.accent, 0.0);
        return;
    }
    let shown = fonts.fit(Face::Ui, size, field.words, room);
    let tw = fonts.measure(Face::Ui, size, &shown);
    if field.selected {
        s.rect(Rect::new(x - 1.0, r.y + 6.0, tw + 2.0, 16.0), look.theme.look.selection, 2.0);
    }
    s.items.push(text(x, tb, size, ui.text, look.show(Theirs::typed(shown))));
    s.rect(Rect::new(x + tw + 1.0, r.y + 7.0, 1.5, 14.0), ui.accent, 0.0);
}

/// `text` in the UI face, its baseline's left end at `(x, baseline)`.
fn text(x: f32, baseline: f32, size: f32, colour: crate::model::theme::Rgba, text: Shown) -> Item {
    Item::Text { x, baseline, face: Face::Ui, size, spacing: 0.0, colour, text }
}
