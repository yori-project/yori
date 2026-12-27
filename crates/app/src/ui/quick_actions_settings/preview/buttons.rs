//! The surface's buttons in the picture: with their groups' names where there
//! is room, else their icons, else one button for all.

use super::super::Hit;
use super::super::controls::{hit, is_over, set, text};
use super::{Card, Shot, pointed_card};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Glyph, Placed, RowAt};
use crate::model::theme::Rgba;
use crate::ui::canvas::Canvas;
use crate::ui::quick_actions::{draw_action_look, draw_dots, draw_glyph};
use crate::ui::quick_actions_group::draw_caret_down;
use crate::ui::text::Face;

/// How much of each button shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tier {
    /// Icons, and the names of groups.
    Named,
    /// Icons.
    Icons,
    /// One button for all.
    One,
}

/// How a place's buttons are sized and lit.
#[derive(Clone, Copy)]
pub(super) struct Style {
    pub size: (f32, f32),
    pub group: f32,
    pub icon: f32,
    pub gap: f32,
    pub radius: f32,
    pub lit: Rgba,
}

/// The roomiest of `tiers` in which the buttons are at most `room` wide, and
/// how wide they are.
pub(super) fn tier(c: &mut Canvas, shot: Shot, style: Style, tiers: &[Tier], room: f32) -> (Tier, f32) {
    let list = shot.all.items(shot.surface, None);
    let mut sized = (Tier::One, style.size.0);
    for tier in tiers {
        sized = (*tier, width(c, shot, style, list, *tier));
        if sized.1 <= room {
            break;
        }
    }
    sized
}

fn width(c: &mut Canvas, shot: Shot, style: Style, list: &[Placed], tier: Tier) -> f32 {
    if tier == Tier::One {
        return style.size.0;
    }
    let widths: f32 = list.iter().map(|p| button_width(c, shot, style, p, tier)).sum();
    widths + style.gap * list.len().saturating_sub(1) as f32
}

fn button_width(c: &mut Canvas, shot: Shot, style: Style, placed: &Placed, tier: Tier) -> f32 {
    match (shot.all.is_group(placed), tier) {
        (false, _) => style.size.0,
        (true, Tier::Named) => {
            let name = shot.w.quick_item(shot.all, placed).name;
            if name.is_empty() {
                return style.group;
            }
            let set = set(c, Face::UiMedium, 12.0, c.ui().text);
            c.measure(set, &name) + style.icon + 32.0
        }
        (true, _) => style.group,
    }
}

/// Draw the buttons `at` the left and top of where they go.
pub(super) fn draw(c: &mut Canvas, shot: Shot, style: Style, tier: Tier, at: (f32, f32)) {
    let list = shot.all.items(shot.surface, None).to_vec();
    if tier == Tier::One {
        let at = Rect::new(at.0, at.1, style.size.0, style.size.1);
        more(c, style, at, |c, icon| draw_glyph(c.s, Glyph::Bolt, icon, c.ui().secondary));
        return;
    }
    let mut x = at.0;
    for placed in &list {
        let width = button_width(c, shot, style, placed, tier);
        one(c, shot, style, (placed, tier), Rect::new(x, at.1, width, style.size.1));
        x += width + style.gap;
    }
}

/// The button of `placed`, in `at`.
pub(super) fn one(c: &mut Canvas, shot: Shot, style: Style, (placed, tier): (&Placed, Tier), at: Rect) {
    let item = shot.w.quick_item(shot.all, placed);
    let ui = c.ui();
    let mid = at.y + at.h / 2.0;
    let icon_at = |x: f32| Rect::new(x, mid - style.icon / 2.0, style.icon, style.icon);
    let Placed::Action(handle) = placed else {
        return plain(c, shot, style, placed, at);
    };
    if !shot.all.is_group(placed) {
        return plain(c, shot, style, placed, at);
    }
    let card = Card::Group(handle.clone());
    light(c, style, at, pointed_card(c).as_ref() == Some(&card));
    let named = tier == Tier::Named && !item.name.is_empty();
    let (icon, caret) = if named {
        (icon_at(at.x + 7.0), at.right() - 11.0)
    } else {
        (icon_at(at.x + (at.w - style.icon) / 2.0 - 5.0), at.right() - 8.0)
    };
    if let Some(look) = &item.look {
        draw_action_look(c, look, icon, false);
    }
    if named {
        let set = set(c, Face::UiMedium, 12.0, ui.text);
        text(c, Rect::new(icon.right() + 6.0, at.y, caret - icon.right() - 10.0, at.h), set, &item.name);
    }
    draw_caret_down(c.s, caret, mid, ui.label);
    let label = if item.name.is_empty() { "group" } else { &item.name };
    opens(c, card, at, label);
}

fn plain(c: &mut Canvas, shot: Shot, style: Style, placed: &Placed, at: Rect) {
    let item = shot.w.quick_item(shot.all, placed);
    let does = Hit::PreviewButton(RowAt::top(placed.clone()));
    let lit = is_over(c, &does);
    light(c, style, at, lit);
    let (cx, cy) = (at.x + at.w / 2.0, at.y + at.h / 2.0);
    let half = style.icon / 2.0;
    if let Some(look) = &item.look {
        draw_action_look(c, look, Rect::new(cx - half, cy - half, style.icon, style.icon), false);
    }
    hit(c, at, does, format!("Preview: {}", item.name));
}

/// The dots after the buttons a sidebar's row has room for.
pub(super) fn dots(c: &mut Canvas, style: Style, at: Rect) {
    more(c, style, at, |c, icon| draw_dots(c.s, icon, c.ui().secondary));
}

fn more(c: &mut Canvas, style: Style, at: Rect, mark: impl FnOnce(&mut Canvas, Rect)) {
    light(c, style, at, pointed_card(c) == Some(Card::More));
    let (cx, cy, half) = (at.x + at.w / 2.0, at.y + at.h / 2.0, style.icon / 2.0);
    mark(c, Rect::new(cx - half, cy - half, style.icon, style.icon));
    opens(c, Card::More, at, "more actions");
}

fn light(c: &mut Canvas, style: Style, at: Rect, lit: bool) {
    if lit {
        c.s.rect(at, style.lit, style.radius);
    }
}

fn opens(c: &mut Canvas, card: Card, at: Rect, name: &str) {
    hit(c, at, Hit::PreviewOpens(card.clone()), format!("Preview: {name}"));
    if let Some(drawn) = &mut c.s.quick_actions {
        drawn.cards.push((card, at));
    }
}
