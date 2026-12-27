//! What the section draws over everything: the picture's cards, an entry's
//! menu, what was last done with its Undo, and what is dragged.

use super::controls::{Shades, centred, hit, is_over, set, text};
use super::{Hit, QuickDrag, drag, preview};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{Note, RowCommand, RowMenu};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::menu_look::{self, Lit};
use crate::ui::scene::Target;
use crate::ui::text::Face;

const ROW: f32 = 32.0;
const PAD: f32 = 5.0;
/// Between a menu's groups of rows.
const DIVIDER: f32 = 11.0;
/// The least from the window's edges.
const EDGE: f32 = 8.0;

/// Draw it, while the section is.
pub(in crate::ui) fn draw(c: &mut Canvas, w: &Workspace, drag: Option<&QuickDrag>) {
    if c.s.quick_actions.is_none() {
        return;
    }
    if let Some(drag) = drag {
        drag::draw_ghost(c, w, drag);
        return;
    }
    preview::open_card(c, w);
    if let Some(note) = &w.quick_actions.said {
        toast(c, note, w.quick_actions.can_undo());
    }
    if let Some(menu) = &w.quick_actions.menu {
        row_menu(c, w, menu);
    }
}

fn toast(c: &mut Canvas, note: &Note, can_undo: bool) {
    const HEIGHT: f32 = 40.0;
    let ui = c.ui();
    let Some(view) = c.s.quick_actions.as_ref().map(|d| d.view) else { return };
    let (words, colour, undo) = match note {
        Note::Done(words) => (words, ui.text, can_undo),
        Note::Refused(words) => (words, ui.needs_you_text, false),
    };
    let set_words = set(c, Face::UiMedium, 13.0, colour);
    let button = if undo { 60.0 } else { 11.0 };
    let width = (c.measure(set_words, words) + 25.0 + button).min(view.w - 2.0 * EDGE);
    let card = Rect::new((view.x + (view.w - width) / 2.0).round(), view.bottom() - HEIGHT - 14.0, width, HEIGHT);
    let edge = Shades::of(ui).edge;
    c.s.boxed(card, ui.dialog, edge, 1.0, HEIGHT / 2.0);
    hit(c, card, Hit::Nothing, words.clone());
    text(c, Rect::new(card.x + 18.0, card.y, card.w - button - 24.0, HEIGHT), set_words, words);
    if undo {
        let at = Rect::new(card.right() - 7.0 - 52.0, card.y + 6.0, 52.0, 28.0);
        if is_over(c, &Hit::Undo) {
            c.s.rect(at, Shades::of(ui).hover, 14.0);
        }
        let set = set(c, Face::UiSemibold, 13.0, ui.focus);
        centred(c, at, set, "Undo");
        hit(c, at, Hit::Undo, "Undo that");
    }
}

fn row_menu(c: &mut Canvas, w: &Workspace, menu: &RowMenu) {
    let items = w.quick_row_menu_items();
    let (ww, wh) = c.s.size;
    let all = Rect::new(0.0, 0.0, ww, wh);
    c.s.unnamed_area(all, Target::QuickActionsSettings(Hit::MenuOutside));
    let plain = set(c, Face::UiMedium, 13.0, c.ui().secondary);
    let widest = items.iter().map(|i| c.measure(plain, &i.words)).fold(0.0, f32::max);
    let width = (widest + 2.0 * PAD + 22.0).clamp(208.0, 320.0);
    let dividers = items.iter().filter(|i| i.divided).count();
    let height = 2.0 * PAD + items.len() as f32 * ROW + dividers as f32 * DIVIDER;
    let below = menu.anchor.bottom() + 4.0;
    let y = if below + height + EDGE <= wh { below } else { (menu.anchor.y - 4.0 - height).max(EDGE) };
    let x = (menu.anchor.right() - width).clamp(EDGE, (ww - width - EDGE).max(EDGE));
    let card = Rect::new(x.round(), y.round(), width, height);
    menu_look::card(c.s, c.ui(), card);
    c.s.unnamed_area(card, Target::QuickActionsSettings(Hit::MenuCard));
    let mut y = card.y + PAD;
    for (i, item) in items.iter().enumerate() {
        if item.divided {
            let line = Rect::new(card.x + 13.0, y + DIVIDER / 2.0, card.w - 26.0, 1.0);
            c.s.rect(line, c.ui().dialog_border, 0.0);
            y += DIVIDER;
        }
        let row = Rect::new(card.x + PAD, y, card.w - 2.0 * PAD, ROW);
        y += ROW;
        let lit = Lit::of(menu.selected == i, is_over(c, &Hit::MenuItem(i)) && item.refused.is_none());
        menu_look::row(c.s, c.ui(), row, lit);
        let colour = item_colour(c, &item.command, item.refused.is_some(), lit);
        text(c, row.inset(0.0, 10.0, 0.0, 10.0), Type { colour, ..plain }, &item.words);
        let label =
            item.refused.as_ref().map_or_else(|| item.words.clone(), |why| format!("{}: {}", item.words, why.words()));
        hit(c, row, Hit::MenuItem(i), label);
    }
}

fn item_colour(c: &Canvas, command: &RowCommand, refused: bool, lit: Lit) -> Rgba {
    let ui = c.ui();
    let colour = match command {
        RowCommand::Remove | RowCommand::Delete => ui.needs_you_text,
        _ if lit == Lit::Plain => ui.secondary,
        _ => ui.text,
    };
    colour.with_alpha(if refused { 0.4 } else { 1.0 })
}
