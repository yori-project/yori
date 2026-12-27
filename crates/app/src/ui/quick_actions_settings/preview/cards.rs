//! The menus in the picture, as the app draws its own: a group's, the one of
//! what has no room, and the `+` menu, which is open.

use super::super::Hit;
use super::super::controls::{caps, faded, hit, is_over, right_text, set, text};
use super::{Card, DIMMED, Shot, pointed_card};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Placed, RowAt, Surface};
use crate::model::workspace::Workspace;
use crate::ui::canvas::Canvas;
use crate::ui::files::terminal_icon;
use crate::ui::menu_look::{self, Lit};
use crate::ui::quick_actions::draw_action_look;
use crate::ui::quick_actions_group::draw_chevron_right;
use crate::ui::text::Face;

const MIN_WIDTH: f32 = 132.0;
const MAX_WIDTH: f32 = 260.0;
const PLUS_WIDTH: f32 = 272.0;
const ROW: f32 = 32.0;
const HEAD: f32 = 24.0;
const PAD: f32 = 5.0;
/// The room of the line over the app's own rows.
const RULE: f32 = 9.0;
/// Between a button and its card.
const GAP: f32 = 4.0;
/// The least from the window's edges.
const EDGE: f32 = 8.0;
/// The buttons a sidebar's row shows itself: its dots have the others.
const INLINE: usize = 4;

/// One row: what it is of, and what its press is.
struct Row<'a> {
    placed: &'a Placed,
    does: Hit,
    /// Its key in the `+` menu.
    digit: Option<usize>,
    /// Show the action's kind hint (`+` menu only, not group dropdowns).
    show_hint: bool,
}

/// Draw the card the pointer has open, over everything.
pub(in super::super) fn open_card(c: &mut Canvas, w: &Workspace) {
    let Some(card) = pointed_card(c) else { return };
    let drawn = c.s.quick_actions.as_ref();
    let Some(anchor) = drawn.and_then(|d| d.cards.iter().find(|(of, _)| *of == card)).map(|(_, at)| *at) else {
        return;
    };
    let all = w.quick_actions_with_draft();
    let shot = Shot { w, all: &all, surface: w.quick_actions.surface };
    let (title, rows): (Option<String>, Vec<RowAt>) = match &card {
        Card::Group(handle) => {
            let rows = all.items(shot.surface, Some(handle)).iter().map(|p| RowAt::child(handle, p.clone()));
            let title = all.find(handle).map(|a| a.definition.label.clone()).filter(|s| !s.is_empty());
            (title, rows.collect())
        }
        Card::More => {
            let from = if shot.surface.is_row() { INLINE } else { 0 };
            let rest = all.items(shot.surface, None).iter().skip(from);
            (None, rest.map(|p| RowAt::top(p.clone())).collect())
        }
    };
    let head = if title.is_some() { HEAD } else { 0.0 };
    let size = CardSize {
        w: open_card_width(c, shot, title.as_deref(), &rows),
        h: 2.0 * PAD + head + rows.len().max(1) as f32 * ROW,
    };
    let at = place(c, shot.surface, anchor, size);
    // Over the gap too, so the pointer gets from the button to the card.
    let bridge = around(anchor, at);
    c.s.unnamed_area(bridge, super::super::Target::QuickActionsSettings(Hit::PreviewCard(card.clone())));
    menu_look::card(c.s, c.ui(), at);
    let mut y = at.y + PAD;
    if let Some(title) = title {
        caps(c, Rect::new(at.x + PAD + 8.0, y, at.w, HEAD), &title);
        y += HEAD;
    }
    if rows.is_empty() {
        let quiet = set(c, Face::Ui, 12.0, c.ui().label);
        text(c, Rect::new(at.x + 13.0, y, at.w - 26.0, ROW), quiet, "Nothing in this group yet");
    }
    for row in rows {
        let does = Hit::PreviewItem(card.clone(), row.clone());
        draw_row(
            c,
            shot,
            Row { placed: &row.placed, does, digit: None, show_hint: false },
            Rect::new(at.x + PAD, y, at.w - 2.0 * PAD, ROW),
        );
        y += ROW;
    }
}

fn open_card_width(c: &mut Canvas, shot: Shot, title: Option<&str>, rows: &[RowAt]) -> f32 {
    let label_set = set(c, Face::UiMedium, 13.0, c.ui().text);
    let mut widest = if rows.is_empty() {
        c.measure(set(c, Face::Ui, 12.0, c.ui().label), "Nothing in this group yet") + 28.0
    } else {
        rows.iter()
            .map(|r| c.measure(label_set, &shot.w.quick_item(shot.all, &r.placed).name) + 56.0)
            .fold(0.0_f32, f32::max)
    };
    if let Some(title) = title {
        let small = c.look.ui_size * 11.0 / 13.0;
        let tw =
            c.fonts.measure_spaced(Face::UiSemibold, small, menu_look::LETTER_SPACING, &title.to_uppercase()) + 30.0;
        widest = widest.max(tw);
    }
    widest.ceil().clamp(MIN_WIDTH, MAX_WIDTH)
}

#[derive(Clone, Copy)]
struct CardSize {
    w: f32,
    h: f32,
}

/// Where a card `size` goes for the button at `anchor`: beside a row of
/// the `+` menu, under any other.
fn place(c: &Canvas, surface: Surface, anchor: Rect, size: CardSize) -> Rect {
    let (ww, wh) = c.s.size;
    let (x, y) = match surface {
        Surface::NewTabMenu if anchor.right() + 2.0 * GAP + size.w + EDGE <= ww => {
            (anchor.right() + 2.0 * GAP, anchor.y - 6.0)
        }
        Surface::NewTabMenu => (anchor.x - 2.0 * GAP - size.w, anchor.y - 6.0),
        Surface::TopBar | Surface::PaneBar => (anchor.right() - size.w, anchor.bottom() + GAP),
        _ => (anchor.x, anchor.bottom() + GAP),
    };
    let held = |at: f32, dim: f32, room: f32| at.clamp(EDGE, (room - dim - EDGE).max(EDGE)).round();
    Rect::new(held(x, size.w, ww), held(y, size.h, wh), size.w, size.h)
}

/// The least rectangle around `card` that reaches `anchor`.
fn around(anchor: Rect, card: Rect) -> Rect {
    if card.x >= anchor.right() {
        return Rect::new(anchor.right(), card.y, card.right() - anchor.right(), card.h);
    }
    let top = card.y.min(anchor.bottom());
    Rect::new(card.x, top, card.w, card.bottom() - top)
}

/// How tall the `+` menu is with the quick actions as they are.
pub(super) fn plus_height(w: &Workspace) -> f32 {
    let own = w.quick_actions_with_draft().items(Surface::NewTabMenu, None).len();
    2.0 * PAD + if own > 0 { HEAD + own as f32 * ROW + RULE } else { 0.0 } + HEAD + ROW
}

/// Draw the `+` menu with its top left at `(x, y)`.
pub(super) fn plus_menu(c: &mut Canvas, shot: Shot, x: f32, y: f32) {
    let list = shot.all.items(Surface::NewTabMenu, None);
    let own = if list.is_empty() { 0.0 } else { HEAD + list.len() as f32 * ROW + RULE };
    let card = Rect::new(x, y, PLUS_WIDTH, 2.0 * PAD + own + HEAD + ROW);
    menu_look::card(c.s, c.ui(), card);
    let row = |y: f32| Rect::new(card.x + PAD, y, card.w - 2.0 * PAD, ROW);
    let mut y = card.y + PAD;
    if !list.is_empty() {
        caps(c, Rect::new(card.x + PAD + 8.0, y, card.w, HEAD), "Quick actions · studio");
        y += HEAD;
        let mut digit = 0;
        for placed in list {
            let at = row(y);
            y += ROW;
            let group = matches!(placed, Placed::Action(_)) && shot.all.is_group(placed);
            digit += usize::from(!group);
            plus_row(c, shot, placed, (!group && digit < 10).then_some(digit), at);
        }
        c.s.rect(Rect::new(card.x + 13.0, y + RULE / 2.0, card.w - 26.0, 1.0), c.ui().dialog_border, 0.0);
        y += RULE;
    }
    faded(c, DIMMED, |c| {
        caps(c, Rect::new(card.x + PAD + 8.0, y, card.w, HEAD), "New tab");
        let at = row(y + HEAD);
        let colour = c.ui().secondary;
        terminal_icon(c.s, at.x + 10.0, at.y + 10.0, 12.0, colour);
        let set = set(c, Face::UiMedium, 13.0, colour);
        text(c, at.inset(0.0, 8.0, 0.0, 34.0), set, "Terminal");
    });
}

fn plus_row(c: &mut Canvas, shot: Shot, placed: &Placed, digit: Option<usize>, at: Rect) {
    let does = match placed {
        Placed::Action(handle) if shot.all.is_group(placed) => {
            let card = Card::Group(handle.clone());
            if let Some(drawn) = &mut c.s.quick_actions {
                drawn.cards.push((card.clone(), at));
            }
            Hit::PreviewOpens(card)
        }
        _ => Hit::PreviewButton(RowAt::top(placed.clone())),
    };
    draw_row(c, shot, Row { placed, does, digit, show_hint: true }, at);
}

fn draw_row(c: &mut Canvas, shot: Shot, row: Row, at: Rect) {
    let ui = c.ui();
    let item = shot.w.quick_item(shot.all, row.placed);
    let opened = matches!(&row.does, Hit::PreviewOpens(card) if pointed_card(c).as_ref() == Some(card));
    let lit = opened || is_over(c, &row.does);
    menu_look::row(c.s, ui, at, Lit::of(false, lit));
    let mid = at.y + at.h / 2.0;
    let icon = Rect::new(at.x + 8.0, mid - 8.0, 16.0, 16.0);
    if let Some(look) = &item.look {
        draw_action_look(c, look, icon, false);
    }
    let mut right = at.right() - 8.0;
    if let Some(digit) = row.digit {
        let key = Rect::new(right, mid, 0.0, 0.0);
        right = menu_look::keycap(c.s, c.look, c.fonts, key, &digit.to_string()) - 8.0;
    } else if matches!(row.does, Hit::PreviewOpens(_)) {
        draw_chevron_right(c.s, right - 4.0, mid, ui.label);
        right -= 14.0;
    }
    let from = icon.right() + 10.0;
    let end = if row.show_hint {
        let quiet = set(c, Face::Ui, 11.0, ui.label);
        let hint = shot.all.kind_of(row.placed).label().to_lowercase();
        right_text(c, Rect::new(from, at.y, (right - from).max(0.0), at.h), quiet, &hint) - 8.0
    } else {
        right
    };
    let set = set(c, Face::UiMedium, 13.0, if lit { ui.text } else { ui.secondary });
    text(c, Rect::new(from, at.y, (end - from).max(0.0), at.h), set, &item.name);
    hit(c, at, row.does, format!("Preview: {}", item.name));
}
