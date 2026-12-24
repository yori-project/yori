//! The form of the snippet being written: its name, its command, why it
//! couldn't be saved, and Save and Cancel.

use super::field::{self, Look as FieldLook};
use super::{BUTTON, Button, CARD_RADIUS, GAP, Hit, LINE, PAD, paragraph, place_button};
use crate::language::Theirs;
use crate::language::messages::{machines, settings, snippets as says, words};
use crate::model::keymap::Platform;
use crate::model::layout::Rect;
use crate::model::snippets::{Draft, Field};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::scene::over;
use crate::ui::text::Face;

/// The lines Command shows at least, and at most before it scrolls.
const LINES: (usize, usize) = (5, 12);

/// What the keys do in the form.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Keys {
    /// They go in its field.
    Typing,
    /// Nothing, while it is being saved.
    Saving,
    /// Something else has the focus.
    Elsewhere,
}

/// The form of `draft` in a card from `column`'s top: where it ends.
pub(super) fn draw(c: &mut Canvas, draft: &Draft, keys: Keys, column: Rect) -> f32 {
    let under = c.s.items.len();
    let inner = Rect::new(column.x + PAD, column.y + PAD, column.w - 2.0 * PAD, 0.0);
    let title = if draft.editing().is_some() { says::edit() } else { says::new() };
    let named = Type { face: Face::UiSemibold, size: c.look.ui_size * 15.0 / 13.0, colour: c.ui().text };
    let title = c.look.show(title);
    c.text(Rect { h: 22.0, ..inner }, named, title);
    let mut y = inner.y + 22.0 + GAP;
    for (which, label) in [(Field::Name, says::name()), (Field::Command, says::command())] {
        let small = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().label };
        let label = c.look.show(label);
        c.text(Rect { y, h: LINE, ..inner }, small, label.clone());
        y += LINE + 4.0;
        let lines = match which {
            Field::Name => 1,
            Field::Command => draft.input(which).editor.line_count().clamp(LINES.0, LINES.1),
        };
        let look = FieldLook { field: which, label, focused: keys == Keys::Typing && draft.field == which, lines };
        y = field::draw(c, draft.input(which), look, Rect { y, ..inner }) + GAP;
    }
    y = note(c, draft, keys, Rect { y, ..inner }) + GAP;
    let save = Button { label: machines::save(), hit: Hit::Save, tip: says::save_named(), strong: true, ringed: false };
    let save = place_button(c, save, inner.x, y);
    let cancel =
        Button { label: words::cancel(), hit: Hit::Cancel, tip: words::cancel(), strong: false, ringed: false };
    place_button(c, cancel, save.right() + 8.0, y);
    let card = Rect { h: y + BUTTON + PAD - column.y, ..column };
    let fill = over(c.ui().text.with_alpha(0.035), c.ui().pane);
    let drawn = c.s.items.split_off(under);
    c.s.rect(card, fill, CARD_RADIUS);
    c.s.items.extend(drawn);
    card.bottom()
}

/// Why it couldn't be saved, else what Enter does: where it ends.
fn note(c: &mut Canvas, draft: &Draft, keys: Keys, at: Rect) -> f32 {
    let size = c.look.ui_size * 12.0 / 13.0;
    if let Some(why) = &draft.error {
        let why = c.look.languages.show(why);
        return paragraph(c, Type { face: Face::UiMedium, size, colour: c.ui().needs_you_text }, &why, at);
    }
    let key = if c.look.platform == Platform::Mac { "⌘Enter" } else { "Ctrl+Enter" };
    let words = match keys {
        Keys::Saving => settings::saving(),
        Keys::Typing | Keys::Elsewhere => says::save_keys(Theirs::keys(key)),
    };
    let words = c.look.show(words);
    paragraph(c, Type { face: Face::Ui, size, colour: c.ui().label }, &words, at)
}
