//! The sidebar's quiet note above its footer (the
//! `PathOnCard` board): while this machine's daemon says direct paths are
//! off, a bordered box with an information mark and its words, wrapped,
//! its foot [`GAP`] over the footer's top. The model leaves it room
//! ([`crate::model::sidebar_note::room`]).

use super::text;
use crate::language::Shown;
use crate::model::blocks::Block;
use crate::model::layout::Rect;
use crate::model::sidebar_note::{GAP, INSET_X, LINE, PAD_Y, note};
use crate::model::workspace::Workspace;
use crate::ui::list_cards::footer_of;
use crate::ui::scene::{Look, Scene, baseline};
use crate::ui::text::{Face, Fonts};

/// Draw the note, if it shows, as wide as the `footer` it sits over, its
/// foot `GAP` above it.
pub(in crate::ui) fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, footer: Rect) {
    let Some(words) = note(w) else { return };
    let ui = &look.theme.ui;
    let (left, right, footer_top) = (footer.x, footer.right(), footer.y);
    let size = text_size(look.ui_size);
    let lines = wrapped(fonts, &look.show(words), size, right - left);
    let h = PAD_Y + lines.len() as f32 * LINE;
    let note = Rect::new(left, footer_top - GAP - h, right - left, h);
    s.boxed(note, Default::default(), ui.button_border, 1.0, 12.0);
    mark(s, look, note.x + 10.0, note.y + 12.0);
    let mut y = note.y + 10.0;
    for line in lines {
        text(s, note.x + 32.0, baseline(fonts, Face::Ui, size, y, LINE), Face::Ui, size, ui.secondary, line);
        y += LINE;
    }
}

/// The note's text, in an interface whose text is `ui_size`.
fn text_size(ui_size: f32) -> f32 {
    ui_size * 12.0 / 13.0
}

/// `words` in the lines of a note `width` wide.
fn wrapped(fonts: &mut Fonts, words: &Shown, size: f32, width: f32) -> Vec<Shown> {
    fonts.wrap(Face::Ui, size, words, (width - INSET_X).max(0.0))
}

/// Tell the model how many lines the note takes, before the rows it leaves
/// less room are laid out.
pub(in crate::ui) fn measure(w: &mut Workspace, ui_size: f32, fonts: &mut Fonts) {
    let Some(words) = note(w) else { return };
    let places = w.outside();
    let Some((account, spot)) = places.open(Block::Account).next() else { return };
    let _guard =
        w.win().node_sizes.as_ref().and_then(|nodes| nodes.get(&account.id)?.font).map(|set| fonts.enter(set.id));
    let width = footer_of(&places, account, spot).w;
    let words = w.languages.show(&words);
    w.win_mut().note_lines = wrapped(fonts, &words, text_size(ui_size), width).len();
}

/// The board's information mark, 14 px, at `(x, y)`: a ring, a dot over
/// a short line.
fn mark(s: &mut Scene, look: &Look, x: f32, y: f32) {
    let colour = look.theme.ui.label;
    let k = 14.0 / 24.0;
    s.boxed(Rect::new(x + 3.0 * k, y + 3.0 * k, 18.0 * k, 18.0 * k), Default::default(), colour, 2.0 * k, 9.0 * k);
    s.line((x + 12.0 * k, y + 11.0 * k), (x + 12.0 * k, y + 17.0 * k), 2.0 * k, colour);
    s.dot(x + 12.0 * k, y + 7.75 * k, 2.0 * k, colour);
}
