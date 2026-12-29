//! A pane's find, drawn: every match in view lit behind
//! the text, in the accent at 25 % and the current one at 55 %, as the
//! viewer's find lights them; and the field at the terminal's top right,
//! under the pane bar: the viewer's find box, then Match case and Regex,
//! the previous and next match, and close.

use super::grid::Grid;
use crate::language::messages::{commands, files};
use crate::language::{Message, Theirs};
use crate::model::layout::{PaneId, Rect};
use crate::model::pane::{Pane, SeenPane};
use crate::model::theme::Rgba;
use crate::ui::find_box::{self, FindBox};
use crate::ui::scene::{Item, Look, Scene, Target, baseline, over};
use crate::ui::text::{Face, Fonts};
use yori_client::find::{Case, Syntax};

/// What a click on the field reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindHit {
    /// The field itself.
    Field,
    /// Match case.
    Case,
    /// Regex.
    Regex,
    /// The previous match.
    Previous,
    /// The next match.
    Next,
    /// Close.
    Close,
}

/// The widest the field is.
const WIDTH: f32 = 400.0;
/// A button in the field.
const BUTTON: f32 = 22.0;

/// Light `pane`'s find matches on row `row` of its view, behind the text
/// as the selection is.
pub(super) fn light_row(s: &mut Scene, grid: &Grid, pane: &Pane, row: usize, accent: Rgba) {
    let y = grid.inner.y + row.saturating_sub(grid.top) as f32 * grid.cell.1;
    for l in pane.lit_on(row) {
        let (a, b) = (usize::from(l.from).max(grid.left), usize::from(l.to).min(grid.left + grid.cols));
        if a < b {
            let alpha = if l.current { 0.55 } else { 0.25 };
            let r = Rect::new(grid.x_of(a as u16), y, (b - a) as f32 * grid.cell.0, grid.cell.1);
            s.rect(r, accent.with_alpha(alpha), 2.0);
        }
    }
}

/// The find field of `pane`, while open, over the top right of its
/// terminal `inner`.
pub fn draw_field(s: &mut Scene, look: &Look, fonts: &mut Fonts, pane: &SeenPane, inner: Rect) {
    let Some(field) = &pane.find.field else { return };
    let query = &pane.find.query;
    let width = WIDTH.min(inner.w - 8.0).max(0.0);
    let r = Rect::new(inner.right() - width, inner.y, width, find_box::HEIGHT);
    let at = |i: f32| Rect::new(r.right() - 4.0 - i * BUTTON, r.y + (r.h - BUTTON) / 2.0, BUTTON, BUTTON);
    let buttons = [
        (at(5.0), FindHit::Case, files::match_case()),
        (at(4.0), FindHit::Regex, files::regex()),
        (at(3.0), FindHit::Previous, files::previous_match()),
        (at(2.0), FindHit::Next, files::next_match()),
        (at(1.0), FindHit::Close, files::close_find()),
    ];
    let said = field.found.said().map(|said| look.show(said));
    let name = look.show(commands::terminal_find());
    let shown = FindBox {
        at: r,
        words: &query.text,
        selected: field.selected,
        empty: name.clone(),
        said,
        said_right: at(5.0).x - 6.0,
    };
    find_box::draw(s, look, fonts, &shown);
    s.hit_area(r, Target::Find(pane.id, FindHit::Field), name);
    let lit = |hit| match hit {
        FindHit::Case => query.case == Case::Matched,
        FindHit::Regex => query.syntax == Syntax::Regex,
        _ => false,
    };
    for (rect, hit, name) in buttons {
        button(s, look, fonts, pane.id, Button { rect, hit, name, lit: lit(hit) });
    }
}

/// One of the field's buttons: where, what, its name, and whether it is
/// on (a toggle).
struct Button {
    rect: Rect,
    hit: FindHit,
    name: Message,
    lit: bool,
}

/// Button `b` of `pane`'s field: lit while on, lighter under the pointer.
fn button(s: &mut Scene, look: &Look, fonts: &mut Fonts, pane: PaneId, b: Button) {
    let ui = &look.theme.ui;
    let target = Target::Find(pane, b.hit);
    let hovered = look.hover.as_ref() == Some(&target);
    if b.lit {
        s.rect(b.rect, ui.accent.with_alpha(0.25), 5.0);
    } else if hovered {
        s.rect(b.rect, over(ui.text.with_alpha(0.12), ui.dialog), 5.0);
    }
    let colour = if b.lit || hovered { ui.text } else { ui.label };
    mark(s, look, fonts, &b, colour);
    s.hit_area(b.rect, target, look.show(b.name));
}

/// What button `b` shows, in `colour`, centred in it: "Aa", ".*", a
/// chevron up or down, or a cross.
fn mark(s: &mut Scene, look: &Look, fonts: &mut Fonts, b: &Button, colour: Rgba) {
    let (cx, cy) = (b.rect.x + BUTTON / 2.0, b.rect.y + BUTTON / 2.0);
    match b.hit {
        FindHit::Case | FindHit::Regex => {
            let text = if b.hit == FindHit::Case { "Aa" } else { ".*" };
            let size = look.ui_size * 11.0 / 13.0;
            let x = cx - fonts.measure(Face::Ui, size, text) / 2.0;
            let baseline = baseline(fonts, Face::Ui, size, b.rect.y, b.rect.h);
            s.items.push(Item::Text {
                x,
                baseline,
                face: Face::Ui,
                size,
                spacing: 0.0,
                colour,
                text: look.show(Theirs::code(text)),
            });
        }
        FindHit::Previous | FindHit::Next => {
            let (w, h) = (4.0, if b.hit == FindHit::Next { 2.5 } else { -2.5 });
            s.line((cx - w, cy - h), (cx, cy + h), 1.5, colour);
            s.line((cx, cy + h), (cx + w, cy - h), 1.5, colour);
        }
        FindHit::Close => {
            let d = 2.75;
            s.line((cx - d, cy - d), (cx + d, cy + d), 1.0, colour);
            s.line((cx + d, cy - d), (cx - d, cy + d), 1.0, colour);
        }
        FindHit::Field => {}
    }
}
