//! The form of the snippet being written: its name, where it runs
//! (`targeting`), its command, why it couldn't be saved, and Save and Cancel.

use super::field::{self, Look as FieldLook};
use super::{Button, CARD_RADIUS, GAP, Hit, LINE, PAD, paragraph, place_button, targeting};
use crate::language::Theirs;
use crate::language::messages::{machines, settings, snippets as says, words};
use crate::model::keymap::Platform;
use crate::model::layout::Rect;
use crate::model::snippets::{Control, Draft, Field};
use crate::model::workspace::Workspace;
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

/// The form as it is drawn.
pub(super) struct Form<'a> {
    pub w: &'a Workspace,
    pub draft: &'a Draft,
    pub keys: Keys,
}

impl Form<'_> {
    /// The control that takes the keys, if they go in the form.
    pub(super) fn keyed(&self) -> Option<Control> {
        (self.keys == Keys::Typing).then(|| self.draft.control())
    }
}

/// `form` in a card from `column`'s top: where it ends.
pub(super) fn draw(c: &mut Canvas, form: &Form, column: Rect) -> f32 {
    let under = c.s.items.len();
    let inner = Rect::new(column.x + PAD, column.y + PAD, column.w - 2.0 * PAD, 0.0);
    let title = if form.draft.editing().is_some() { says::edit() } else { says::new() };
    let named = Type { face: Face::UiSemibold, size: c.look.ui_size * 15.0 / 13.0, colour: c.ui().text };
    let title = c.look.show(title);
    c.text(Rect { h: 22.0, ..inner }, named, title);
    let mut y = text_field(c, form, Field::Name, Rect { y: inner.y + 22.0 + GAP, ..inner }) + GAP;
    y = targeting::draw(c, form, Rect { y, ..inner });
    y = text_field(c, form, Field::Command, Rect { y, ..inner }) + GAP;
    y = note(c, form, Rect { y, ..inner }) + GAP;
    y = buttons(c, inner.x, y) + PAD;
    let card = Rect { h: y - column.y, ..column };
    let fill = over(c.ui().text.with_alpha(0.035), c.ui().pane);
    let drawn = c.s.items.split_off(under);
    c.s.rect(card, fill, CARD_RADIUS);
    c.s.items.extend(drawn);
    card.bottom()
}

/// `field` under its name: where it ends.
fn text_field(c: &mut Canvas, form: &Form, field: Field, at: Rect) -> f32 {
    let input = form.draft.input(field);
    let (label, lines) = match field {
        Field::Name => (says::name(), 1),
        Field::Command => (says::command(), input.editor.line_count().clamp(LINES.0, LINES.1)),
    };
    let small = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().label };
    let label = c.look.show(label);
    c.text(Rect { h: LINE, ..at }, small, label.clone());
    let look = FieldLook { field, label, focused: form.keyed() == Some(Control::Field(field)), lines };
    field::draw(c, input, look, Rect { y: at.y + LINE + 4.0, ..at })
}

/// Save and Cancel, their left top at `(x, y)`: where they end.
fn buttons(c: &mut Canvas, x: f32, y: f32) -> f32 {
    let save = Button { label: machines::save(), hit: Hit::Save, tip: says::save_named(), strong: true, ringed: false };
    let save = place_button(c, save, x, y);
    let cancel =
        Button { label: words::cancel(), hit: Hit::Cancel, tip: words::cancel(), strong: false, ringed: false };
    place_button(c, cancel, save.right() + 8.0, y).bottom()
}

/// Why it couldn't be saved, else what Enter does: where it ends.
fn note(c: &mut Canvas, form: &Form, at: Rect) -> f32 {
    let size = c.look.ui_size * 12.0 / 13.0;
    if let Some(why) = &form.draft.error {
        let why = c.look.languages.show(why);
        return paragraph(c, Type { face: Face::UiMedium, size, colour: c.ui().needs_you_text }, &why, at);
    }
    let key = if c.look.platform == Platform::Mac { "⌘Enter" } else { "Ctrl+Enter" };
    let words = match form.keys {
        Keys::Saving => settings::saving(),
        Keys::Typing | Keys::Elsewhere => says::save_keys(Theirs::keys(key)),
    };
    let words = c.look.show(words);
    paragraph(c, Type { face: Face::Ui, size, colour: c.ui().label }, &words, at)
}
