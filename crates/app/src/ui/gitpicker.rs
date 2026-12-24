//! Drawing a picker of the git menu from
//! `model::git_picker`: a stash, a branch or a remote to pick, in the
//! branch switcher's look (`changes::switcher`): a 320 px card in the dialog's
//! colours under the branch button, a filter field at its top, then rows of 28
//! px, each with what it says and, muted at the right, a stash's age or
//! "remote".

use super::canvas::{Canvas, Type};
use super::scene::Target;
use super::text::Face;
use crate::language::messages::changes;
use crate::language::{Said, Theirs};
use crate::model::git_menu::Hit;
use crate::model::git_picker::{Item, Picker};
use crate::model::layout::Rect;
use crate::model::switcher::ROWS;

/// A row's height.
const ROW: f32 = 28.0;
/// The filter field's height.
const FIELD: f32 = 34.0;

/// The picker's card under `anchor` (above it where the window has no
/// room below), over everything.
pub(super) fn draw(c: &mut Canvas, picker: &Picker, anchor: Rect) {
    let ui = c.ui();
    let small = c.look.ui_size * 12.0 / 13.0;
    let (ww, wh) = c.s.size;
    let items = picker.shown();
    let width = 320.0f32.min(ww - 16.0);
    let height = 8.0 + FIELD + 6.0 + items.len().clamp(1, ROWS) as f32 * ROW + 8.0;
    let x = anchor.x.min(ww - width - 8.0).max(8.0);
    let below = anchor.bottom() + 4.0;
    let y = if below + height < wh { below } else { (anchor.y - 4.0 - height).max(8.0) };
    let card = Rect::new(x, y, width, height);
    c.s.boxed(card, ui.dialog, ui.dialog_border, 1.0, 10.0);
    c.s.unnamed_area(card, Target::GitMenu(Hit::Card));
    field(c, picker, Rect::new(card.x + 8.0, card.y + 8.0, card.w - 16.0, FIELD));
    let mut row = Rect::new(card.x + 6.0, card.y + 8.0 + FIELD + 6.0, card.w - 12.0, ROW);
    if let Some((line, problem)) = said(picker, items.is_empty()) {
        let colour = if problem { ui.needs_you_text } else { ui.label };
        let set = Type { face: Face::Ui, size: small, colour };
        let line = c.fonts.fit_shown(set.face, set.size, c.look.show(line), row.w - 16.0);
        c.text(row.inset(0.0, 0.0, 0.0, 8.0), set, line);
    }
    for (i, item) in items.iter().enumerate().skip(picker.first_drawn()).take(ROWS) {
        draw_row(c, row, item, Place { index: i, selected: i == picker.selected });
        row.y += ROW;
    }
}

/// A row's place among those shown, and whether the keys are on it.
struct Place {
    index: usize,
    selected: bool,
}

/// One row: what it says, and its meta muted at the right.
fn draw_row(c: &mut Canvas, row: Rect, item: &Item, Place { index, selected }: Place) {
    let ui = c.ui();
    let target = Target::GitMenu(Hit::Pick(index));
    if selected {
        c.s.rect(row, ui.selected, 7.0);
    } else if c.look.hover.as_ref() == Some(&target) {
        c.s.rect(row, ui.selected.with_alpha(0.5), 7.0);
    }
    let meta = Type { face: Face::Ui, size: c.look.ui_size * 11.0 / 13.0, colour: ui.label };
    let aside = item.meta.as_ref().map(|m| c.look.languages.show(m));
    let meta_w = aside.as_ref().map_or(0.0, |m| c.measure(meta, m.text()) + 8.0);
    let colour = if selected { ui.text } else { ui.secondary };
    let set = Type { face: Face::Mono, size: c.look.ui_size * 12.0 / 13.0, colour };
    let label = c.fit(set, &item.label, (row.w - 20.0 - meta_w).max(0.0));
    c.text(row.inset(0.0, 0.0, 0.0, 10.0), set, c.look.show(Theirs::name(label)));
    if let Some(m) = aside {
        c.text(row.inset(0.0, 0.0, 0.0, row.w - meta_w), meta, m);
    }
    c.s.hit_area(row, target, c.look.show(Theirs::name(&item.label)));
}

/// What the card says in place of rows, and whether it is a problem.
fn said(picker: &Picker, empty: bool) -> Option<(Said, bool)> {
    match (&picker.problem, &picker.items) {
        (Some(problem), _) => Some((problem.clone(), true)),
        (None, None) => Some((changes::listing().into(), false)),
        (None, Some(_)) if empty => Some((changes::nothing_matches().into(), false)),
        _ => None,
    }
}

/// The filter field: what's typed, or what the picker is for.
fn field(c: &mut Canvas, picker: &Picker, field: Rect) {
    let ui = c.ui();
    c.s.boxed(field, ui.field, ui.accent, 1.0, 8.0);
    let (shown, colour) = match picker.filter.is_empty() {
        true => (c.look.show(picker.purpose.hint()), ui.label),
        false => (c.look.show(Theirs::typed(&picker.filter)), ui.text),
    };
    let set = Type { face: Face::Ui, size: c.look.ui_size, colour };
    let shown = c.fonts.fit_shown(set.face, set.size, shown, field.w - 24.0);
    let typed = if picker.filter.is_empty() { 0.0 } else { c.measure(set, shown.text()) };
    c.text(field.inset(0.0, 0.0, 0.0, 10.0), set, shown);
    if c.look.focused {
        c.s.rect(Rect::new((field.x + 11.0 + typed).round(), field.y + 8.0, 1.5, field.h - 16.0), ui.accent, 0.0);
    }
}
