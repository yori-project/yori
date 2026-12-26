//! What can be added to a surface, or to a group: searched, pressed to add it,
//! or dragged where it goes.

use super::super::controls::{
    Button, Kind, Shades, caps, dots, faded, hit, is_over, plus, right_text, set, square, text, tick,
};
use super::super::field::{self, Field};
use super::super::{Hit, Page};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Placed, Refusal};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{KeysIn, LibraryRow, MenuOf};
use crate::ui::canvas::Canvas;
use crate::ui::quick_actions::draw_action_look;
use crate::ui::text::Face;

/// The search over the rows.
pub(super) const SEARCH: f32 = field::HEIGHT + 6.0;
/// "Make your own…", under them.
pub(super) const FOOT: f32 = 51.0;
/// The search's mark, before its words.
pub(in super::super) const BEFORE: f32 = 21.0;
const ROW: f32 = 34.0;

/// Draw the search in `at`, from its top.
pub(super) fn search(c: &mut Canvas, w: &Workspace, at: Rect) {
    let at = Rect { h: field::HEIGHT, ..at };
    let field = Field {
        input: &w.quick_actions.search,
        placeholder: "Search",
        label: "Search actions to add",
        hit: Hit::SearchField,
        focused: w.quick_actions_shown() && w.quick_actions.keys == KeysIn::Search,
        face: Face::UiMedium,
        before: BEFORE,
    };
    field.draw(c, at);
    let colour = c.ui().label;
    crate::ui::scene::magnifier(c.s, at.x + 11.0, at.y + 11.0, 12.0, colour);
}

/// Draw "Make your own…" in `at`, from its top.
pub(super) fn foot(c: &mut Canvas, at: Rect) {
    c.s.rect(Rect { h: 1.0, ..at }, c.ui().border, 0.0);
    let make = Button {
        words: "Make your own…",
        label: "Make your own quick action",
        hit: Hit::New,
        kind: Kind::Plain,
        adds: false,
    };
    make.draw(c, Rect::new(at.x, at.y + 11.0, at.w, 30.0));
}

/// Draw the rows in `at`, from its top: where they end.
pub(super) fn draw(c: &mut Canvas, page: Page, at: Rect) -> f32 {
    let sections = page.w.quick_library();
    if sections.is_empty() {
        let quiet = set(c, Face::Ui, 12.0, c.ui().label);
        let none = format!("Nothing called “{}”", page.w.quick_actions.search.editor.text());
        text(c, Rect { h: 32.0, ..at }, quiet, &none);
        return at.y + 32.0;
    }
    let mut y = at.y + 4.0;
    for (heading, rows) in sections {
        caps(c, Rect::new(at.x + 4.0, y, at.w, 24.0), heading);
        y += 27.0;
        for item in rows {
            row(c, page, &item, Rect::new(at.x - 2.0, y, at.w + 2.0, ROW));
            y += ROW;
        }
        y += 8.0;
    }
    y
}

fn row(c: &mut Canvas, page: Page, row: &LibraryRow, at: Rect) {
    let ui = c.ui();
    let add = Hit::Library(row.placed.clone());
    let menu = match &row.placed {
        Placed::Action(handle) => Some(Hit::Menu(MenuOf::Own(handle.clone()))),
        _ => None,
    };
    let lit = page.drag.is_none() && (is_over(c, &add) || menu.as_ref().is_some_and(|m| is_over(c, m)));
    if lit && (row.refused.is_none() || menu.is_some()) {
        c.s.rect(at, Shades::of(ui).tile, 9.0);
    }
    let name = &row.item.name;
    hit(c, at, add, label(name, row.refused.as_ref()));
    let mut right = at.right() - 8.0;
    if let Some(menu) = menu.filter(|_| lit) {
        square(c, Rect::new(right - 24.0, at.y + 3.0, 28.0, 28.0), menu, &format!("Options for {name}"), dots);
        right -= 34.0;
    }
    let mid = at.y + ROW / 2.0;
    let end = mark(c, Rect { w: right - at.x, ..at }, row.refused.as_ref(), lit);
    let alpha = if row.refused.is_some() { 0.4 } else { 1.0 };
    let icon = Rect::new(at.x + 6.0, mid - 9.0, 18.0, 18.0);
    let from = icon.right() + 10.0;
    faded(c, alpha, |c| {
        if let Some(look) = &row.item.look {
            draw_action_look(c, look, icon, false);
        }
        let set = set(c, Face::UiMedium, 13.0, ui.secondary);
        text(c, Rect::new(from, at.y, end - from, ROW), set, name);
    });
}

fn label(name: &str, refused: Option<&Refusal>) -> String {
    match refused {
        None => format!("Add {name}"),
        Some(why) => format!("{name}: {}", why.words()),
    }
}

/// Draw at the end of `at` whether what it is of can be added: where what is
/// before it ends.
fn mark(c: &mut Canvas, at: Rect, refused: Option<&Refusal>, lit: bool) -> f32 {
    let (ui, right, mid) = (c.ui(), at.right(), at.y + at.h / 2.0);
    match refused {
        None if lit => plus(c, right - 6.0, mid, 11.0, ui.text),
        None => return right,
        Some(Refusal::Already(_)) => tick(c, right - 6.0, mid, ui.label),
        Some(why) => {
            let quiet = set(c, Face::Ui, 12.0, ui.label);
            let says = if *why == Refusal::NeedsPane { "panes only" } else { "full" };
            return right_text(c, at, quiet, says) - 8.0;
        }
    }
    right - 18.0
}
