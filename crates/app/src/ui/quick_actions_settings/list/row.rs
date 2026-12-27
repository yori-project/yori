//! One entry of a surface's list, and a group's open well.

use super::super::controls::{Shades, centred, dots, faded, grip, hit, is_over, plus, right_text, set, square, text};
use super::super::drag::{QuickDrag, Verdict};
use super::super::{Hit, Page};
use super::layout::{Block, Kids};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Placed, RowAt};
use crate::model::theme::Rgba;
use crate::model::workspace::quick_actions::{ActionLook, MenuOf, QuickItem};
use crate::ui::canvas::Canvas;
use crate::ui::quick_actions::draw_action_look;
use crate::ui::scene::over;
use crate::ui::text::Face;

/// The most small icons a closed group shows.
const MINIS: usize = 6;

/// One row to draw.
struct Row<'a> {
    row: RowAt,
    rect: Rect,
    item: QuickItem,
    /// The group it heads, and whether that is open.
    heads: Option<(&'a str, bool)>,
}

/// Draw the top-level entry `block`.
pub(super) fn block(c: &mut Canvas, page: Page, block: &Block) {
    let (ui, read) = (c.ui(), &page.w.quick_actions);
    let shades = Shades::of(ui);
    let row = RowAt::top(block.placed.clone());
    let selected = read.selected.as_ref() == Some(&row);
    let lifted = page.drag.is_some_and(|d| d.lifts(&row));
    if lifted {
        c.s.boxed(block.rect, Rgba::default(), shades.edge, 1.5, 12.0);
    } else {
        let into = goes_into(page, block);
        let ring = if selected || into && block.kids.is_none() { ui.focus.with_alpha(0.7) } else { Rgba::default() };
        c.s.boxed(outset(block.rect), shades.tile, ring, 1.5, 13.5);
    }
    let heads = block.group_handle().map(|handle| (handle, block.kids.is_some()));
    let item = page.w.quick_item(&read.file, &block.placed);
    faded(c, if lifted { 0.3 } else { 1.0 }, |c| {
        draw_row(c, page, Row { row, rect: block.head, item, heads });
        if let Some((handle, kids)) = block.group_handle().zip(block.kids.as_ref()) {
            well(c, page, block, (handle, kids));
        }
    });
}

/// The edge of `r` is drawn around it, not inside.
fn outset(r: Rect) -> Rect {
    r.inset(-1.5, -1.5, -1.5, -1.5)
}

/// Whether a drag would go into `block`'s group.
fn goes_into(page: Page, block: &Block) -> bool {
    page.drag.and_then(QuickDrag::group_entered).is_some_and(|g| block.group_handle() == Some(g))
}

fn well(c: &mut Canvas, page: Page, block: &Block, (handle, kids): (&str, &Kids)) {
    let (ui, read) = (c.ui(), &page.w.quick_actions);
    let shades = Shades::of(ui);
    let into = goes_into(page, block);
    let ring = if into { ui.focus.with_alpha(0.7) } else { Rgba::default() };
    c.s.boxed(kids.well, shades.well, ring, 1.5, 9.0);
    let look = page.w.quick_item(&read.file, &block.placed).look;
    let tint = match look {
        Some(ActionLook::Glyph(_, tint)) => tint.colour(ui),
        _ => ui.label,
    };
    let guide = Rect::new(kids.well.x - 7.0, kids.well.y + 5.0, 2.0, kids.well.h - 10.0);
    c.s.rect(guide, tint.with_alpha(0.55), 1.0);
    for (placed, rect) in &kids.rows {
        let row = RowAt::child(handle, placed.clone());
        let item = page.w.quick_item(&read.file, placed);
        let lifted = page.drag.is_some_and(|d| d.lifts(&row));
        if lifted {
            c.s.boxed(*rect, Rgba::default(), shades.edge, 1.5, 7.0);
        }
        faded(c, if lifted { 0.3 } else { 1.0 }, |c| {
            draw_row(c, page, Row { row, rect: *rect, item, heads: None });
        });
    }
    foot(c, page, handle, kids);
}

/// "Add an action", at the end of a group's rows.
fn foot(c: &mut Canvas, page: Page, handle: &str, kids: &Kids) {
    let ui = c.ui();
    let does = Hit::AddTo(Some(handle.into()));
    let bare = kids.rows.is_empty();
    let aimed = bare && page.drag.and_then(QuickDrag::group_entered) == Some(handle);
    let colour = match (aimed, is_over(c, &does)) {
        (true, _) => ui.focus,
        (false, true) => ui.text,
        (false, false) => ui.label,
    };
    let quiet = set(c, Face::Ui, 12.0, colour);
    let words = if bare { "Drop actions here, or press to add" } else { "Add an action" };
    let row = kids.foot;
    let x = if bare { row.x + ((row.w - c.measure(quiet, words) - 20.0) / 2.0).max(6.0) } else { row.x + 29.0 };
    plus(c, x + 5.0, row.y + row.h / 2.0, 10.0, colour);
    let from = x + if bare { 20.0 } else { 23.0 };
    text(c, Rect::new(from, row.y, row.right() - from, row.h), quiet, words);
    let name = page.w.quick_actions.file.place_name(page.w.quick_actions.surface, Some(handle));
    hit(c, row, does, format!("Add an action to {name}"));
}

/// What `row` is called: an entry of a group, with its group.
fn full_name(page: Page, row: &Row) -> String {
    let read = &page.w.quick_actions;
    let own = if row.item.name.is_empty() && row.heads.is_some() { "group" } else { &row.item.name };
    match &row.row.parent {
        Some(group) => format!("{own} in {}", read.file.place_name(read.surface, Some(group))),
        None => own.into(),
    }
}

/// Whether `row` is pointed at, or its menu is open.
fn is_lit(c: &Canvas, page: Page, row: &Row) -> bool {
    let of = MenuOf::Row(row.row.clone());
    let menu_open = page.w.quick_actions.menu.as_ref().is_some_and(|m| m.of == of);
    let fold = row.heads.map(|(handle, _)| Hit::Fold(handle.into()));
    let mut parts = [Some(Hit::Row(row.row.clone())), Some(Hit::Menu(of)), fold].into_iter().flatten();
    page.drag.is_none() && (menu_open || parts.any(|part| is_over(c, &part)))
}

fn draw_row(c: &mut Canvas, page: Page, row: Row) {
    let menu = Hit::Menu(MenuOf::Row(row.row.clone()));
    let select = Hit::Row(row.row.clone());
    let lit = is_lit(c, page, &row);
    let child = row.row.parent.is_some();
    background(c, page, &row, lit);
    let ui = c.ui();
    let mid = row.rect.y + row.rect.h / 2.0;
    let (grip_at, icon_at, size) = if child { (12.0, 26.0, 18.0) } else { (14.0, 29.0, 20.0) };
    grip(c, row.rect.x + grip_at, mid, ui.label.with_alpha(if lit { 1.0 } else { 0.45 }));
    let icon = Rect::new(row.rect.x + icon_at, mid - size / 2.0, size, size);
    if let Some(look) = &row.item.look {
        draw_action_look(c, look, icon, false);
    }
    let name = full_name(page, &row);
    hit(c, row.rect, select, format!("Quick action: {name}"));
    let end = tail(c, &row, (menu, lit), &name);
    let face = if row.heads.is_some() { Face::UiSemibold } else { Face::UiMedium };
    let set = set(c, face, 13.0, ui.text);
    let from = icon.right() + 11.0;
    let minis_x = if row.item.name.is_empty() {
        from
    } else {
        text(c, Rect { x: from, w: end - from, ..row.rect }, set, &row.item.name) + 12.0
    };
    if let Some((_, false)) = row.heads {
        minis(c, page, &row.row.placed, Rect { x: minis_x, w: (end - minis_x).max(0.0), ..row.rect });
    }
    if let Some(ring) = Ring::of(page, &row.row) {
        ring.draw(c, row.rect);
    }
}

fn background(c: &mut Canvas, page: Page, row: &Row, lit: bool) {
    let ui = c.ui();
    let shades = Shades::of(ui);
    let selected = page.w.quick_actions.selected.as_ref() == Some(&row.row);
    let radius = if row.row.parent.is_some() { 7.0 } else { 12.0 };
    if selected && row.row.parent.is_some() {
        let fill = over(ui.focus.with_alpha(0.12), shades.tile);
        c.s.boxed(row.rect, fill, ui.focus.with_alpha(0.65), 1.5, radius);
    } else if selected {
        c.s.rect(row.rect, over(ui.focus.with_alpha(0.09), shades.tile), radius);
    } else if lit {
        c.s.rect(row.rect, if row.row.parent.is_some() { shades.tile } else { shades.hover }, radius);
    }
}

/// What is at a row's right: its fold, and its menu or, while the pointer is
/// elsewhere, its kind. Where it starts.
fn tail(c: &mut Canvas, row: &Row, (menu, lit): (Hit, bool), name: &str) -> f32 {
    let mut right = row.rect.right() - if row.row.parent.is_some() { 10.0 } else { 14.0 };
    let mid = row.rect.y + row.rect.h / 2.0;
    if let Some((handle, open)) = row.heads {
        let at = Rect::new(right - 22.0, mid - 14.0, 28.0, 28.0);
        let fold = Hit::Fold(handle.into());
        if open {
            square(c, at, fold, &format!("Collapse {name}"), fold_open);
        } else {
            square(c, at, fold, &format!("Expand {name}"), fold_shut);
        }
        right = at.x - 2.0;
    }
    if lit {
        let at = Rect::new(right - if row.heads.is_some() { 28.0 } else { 22.0 }, mid - 14.0, 28.0, 28.0);
        square(c, at, menu, &format!("Options for {name}"), dots);
        return at.x - 6.0;
    }
    let quiet = set(c, Face::Ui, 12.0, c.ui().label);
    let room = (row.rect.w * 0.45).min(right - row.rect.x);
    right_text(c, Rect { x: right - room, w: room, ..row.rect }, quiet, &row.item.hint) - 8.0
}

fn fold_open(c: &mut Canvas, x: f32, y: f32, colour: Rgba) {
    crate::ui::files::chevron(c.s, x - 6.0, y - 6.0, 12.0, true, colour);
}

fn fold_shut(c: &mut Canvas, x: f32, y: f32, colour: Rgba) {
    crate::ui::files::chevron(c.s, x - 6.0, y - 6.0, 12.0, false, colour);
}

/// The icons of what a closed group holds, where there is room.
fn minis(c: &mut Canvas, page: Page, group: &Placed, at: Rect) {
    let file = &page.w.quick_actions.file;
    let fit = ((at.w / 20.0).max(0.0) as usize).min(MINIS);
    for (i, placed) in file.items_of(group).iter().take(fit).enumerate() {
        let icon = Rect::new(at.x + i as f32 * 20.0, at.y + (at.h - 15.0) / 2.0, 15.0, 15.0);
        if let Some(look) = page.w.quick_item(file, placed).look {
            faded(c, 0.8, |c| draw_action_look(c, &look, icon, false));
        }
    }
}

/// An entry a drag would go together with, or into as a whole.
struct Ring {
    words: &'static str,
    refused: bool,
}

impl Ring {
    fn of(page: Page, row: &RowAt) -> Option<Ring> {
        let (aim, refused) = match page.drag?.verdict() {
            Verdict::Goes(aim) => (aim, false),
            Verdict::Refused(aim, _) => (aim, true),
            Verdict::Nowhere | Verdict::Stays => return None,
        };
        let ringed = row.parent.is_none() && aim.ringed().as_ref() == Some(&row.placed);
        ringed.then_some(Ring { words: if aim.whole { "Add" } else { "New group" }, refused })
    }

    fn draw(self, c: &mut Canvas, at: Rect) {
        let ui = c.ui();
        let colour = if self.refused { ui.needs_you_text } else { ui.focus };
        c.s.boxed(at, colour.with_alpha(0.14), colour, 2.0, 12.0);
        let set = set(c, Face::UiSemibold, 12.0, ui.pane);
        let width = c.measure(set, self.words) + 22.0;
        let badge = Rect::new(at.right() - 10.0 - width, at.y + (at.h - 24.0) / 2.0, width, 24.0);
        c.s.rect(badge, colour, 12.0);
        centred(c, badge, set, self.words);
    }
}
