//! The form's controls for where a snippet runs: the lists of machines and of
//! what it runs in, and the switch for always opening a new tab, each on a
//! line with its name, and under a list what is doubtful about its choice.

use super::form::Form;
use super::{GAP, Hit, paragraph};
use crate::language::messages::snippets as says;
use crate::language::{Message, Said};
use crate::model::layout::Rect;
use crate::model::snippets::Control;
use crate::model::theme::Rgba;
use crate::model::workspace::{DropdownRow, SnippetDropdown};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::form::controls::{self, CONTROL, Dropdown, Extent, Place, Shows};
use crate::ui::scene::Target;
use crate::ui::text::Face;

/// Between a control and the ring around it while it has the keys.
const RING: f32 = 2.0;
/// Between a name and its control, side by side or one over the other.
const NAME_GAP: f32 = 8.0;

/// The controls from `at`'s top: where they end.
pub(super) fn draw(c: &mut Canvas, form: &Form, at: Rect) -> f32 {
    let mut y = at.y;
    for row in [SnippetDropdown::Machine, SnippetDropdown::Target] {
        y = list(c, form, row, Rect { y, ..at }) + GAP;
    }
    if form.draft.offers_new_tab() {
        y = new_tab(c, form, Rect { y, ..at }) + GAP;
    }
    y
}

/// `row`'s drop-down button, and what is doubtful about its choice: where
/// that ends.
fn list(c: &mut Canvas, form: &Form, row: SnippetDropdown, at: Rect) -> f32 {
    let control = match row {
        SnippetDropdown::Machine => Control::Machine,
        SnippetDropdown::Target => Control::Target,
    };
    let whole = beside_name(c, row.name(), controls::field_extent(), at);
    ring(c, form, control, whole);
    let place = Place { right: whole.right(), y: whole.y, key: row.key(), name: row.name().into(), under: false };
    let row_of = DropdownRow::Snippet(row);
    let words = form.w.dropdown_shows(row_of);
    let open = form.w.win().dropdown.as_ref().is_some_and(|list| list.row == row_of);
    controls::dropdown(c.s, c.look, c.fonts, place, Dropdown { row: row_of, shows: Shows { words: &words, open } });
    match doubt(c, form, row) {
        Some((why, colour)) => {
            let set = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour };
            let why = c.look.languages.show(&why);
            paragraph(c, set, &why, Rect { y: whole.bottom() + NAME_GAP / 2.0, ..at })
        }
        None => whole.bottom(),
    }
}

/// What is doubtful about `row`'s choice: a machine or an agent there is
/// none of is a warning, an agent not on its machine only said.
fn doubt(c: &Canvas, form: &Form, row: SnippetDropdown) -> Option<(Said, Rgba)> {
    let targeting = form.draft.targeting();
    let unknown = match row {
        SnippetDropdown::Machine => form.w.machine_in_doubt(targeting),
        SnippetDropdown::Target => form.w.agent_in_doubt(targeting),
    };
    if let Some(why) = unknown {
        return Some((why, c.ui().needs_you_text));
    }
    let missing = form.w.agent_missing_there(targeting).filter(|_| row == SnippetDropdown::Target)?;
    Some((missing, c.ui().label))
}

/// The switch: where it ends.
fn new_tab(c: &mut Canvas, form: &Form, at: Rect) -> f32 {
    let whole = beside_name(c, says::always_new_tab(), controls::switch_extent(), at);
    ring(c, form, Control::NewTab, whole);
    let (key, name) = (Control::NewTab.as_str(), says::always_new_tab().into());
    let place = Place { right: whole.right(), y: whole.y, key, name, under: false };
    let on = form.draft.targeting().new_tab();
    controls::switch_to(c.s, c.look, place, on, Target::Snippets(Hit::NewTab));
    whole.bottom()
}

/// `name` at `at`'s left, and where a control of `size` goes: at its right,
/// or under it where the form is too narrow for both.
fn beside_name(c: &mut Canvas, name: Message, size: Extent, at: Rect) -> Rect {
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().label };
    let name = c.look.show(name);
    let beside = c.measure(set, name.text()) + NAME_GAP + size.w <= at.w;
    c.text(Rect { h: if beside { CONTROL } else { super::LINE }, ..at }, set, name);
    let (x, y) = if beside { (at.right() - size.w, at.y) } else { (at.x, at.y + super::LINE + NAME_GAP / 2.0) };
    Rect::new(x, y, size.w, size.h)
}

/// The accent's ring around `control`, drawn at `at`, while it has the keys.
/// The page scrolls to it as to a field's caret.
fn ring(c: &mut Canvas, form: &Form, control: Control, at: Rect) {
    if form.keyed() != Some(control) {
        return;
    }
    c.s.cursor = Some(at);
    if c.look.focused {
        let around = Rect::new(at.x - RING, at.y - RING, at.w + 2.0 * RING, at.h + 2.0 * RING);
        c.s.boxed(around, c.ui().pane, c.ui().accent, 1.0, 12.0);
    }
}
