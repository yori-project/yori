//! Top bar quick actions cluster, drawn at the tab strip's right end directly
//! to the left of Jump anywhere (`⌘K`). Groups show icon + short label + `▾`
//! when space allows, fall back to icon + `▾` when tighter, and collapse to a
//! single `⚡` overflow button if tabs crowd the strip.

use super::canvas::Canvas;
use super::chrome;
use super::quick_actions::{draw_action_look, draw_glyph};
use super::quick_actions_group::draw_caret_down;
use super::scene::{Item, Look, Scene, Target, baseline, over, size};
use super::text::{Face, Fonts};
use crate::language::Said;
use crate::model::layout::Rect;
use crate::model::quick_actions::{Glyph, Placed, Surface};
use crate::model::strip;
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{MoreAnchor, PressedAt, QuickButton};

const BUTTON: f32 = size::TAB;
const GROUP_COMPACT: f32 = 34.0;
const ICON: f32 = 13.0;
const CLUSTER_PAD: f32 = 4.0;
const ITEM_GAP: f32 = 2.0;
pub(super) const GAP_TO_JUMP: f32 = 8.0;
const MAX_GROUP_LABEL: f32 = 96.0;
const MIN_TABS_COMPACT: f32 = 180.0;
const MIN_TABS_MENU: f32 = 120.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tier {
    None,
    Full,
    Compact,
    Menu,
}

/// Tab strip widths used to size the top-bar quick actions cluster.
pub(crate) struct StripBudget {
    pub strip_w: f32,
    pub resting: f32,
    pub other_controls: f32,
    pub jump_full: f32,
}

/// Geometry where the top-bar quick actions cluster is drawn beside `⌘K`.
pub(crate) struct StripPlace {
    pub band: Rect,
    pub row_y: f32,
    pub jump_at: Rect,
}

/// Planned top-bar quick actions cluster beside `⌘K`.
pub(crate) struct TopBarPlan {
    buttons: Vec<QuickButton>,
    widths: Vec<f32>,
    tier: Tier,
    /// Width of the drawn cluster itself (`0.0` when empty or hidden).
    pub width: f32,
    /// Total horizontal space reserved from the tab strip (`width + gap`).
    pub reserved: f32,
}

/// Plan the top-bar quick actions cluster for `budget`.
pub(crate) fn plan(w: &Workspace, look: &Look, fonts: &mut Fonts, budget: StripBudget) -> TopBarPlan {
    let buttons = w.quick_buttons(Surface::TopBar, &PressedAt::TopBar);
    if buttons.is_empty() {
        return empty_plan();
    }
    let full_widths: Vec<f32> = buttons.iter().map(|b| item_width(b, true, look, fonts)).collect();
    let full_w = cluster_width(&full_widths);
    let compact_widths: Vec<f32> = buttons.iter().map(|b| item_width(b, false, look, fonts)).collect();
    let compact_w = cluster_width(&compact_widths);
    let menu_w = BUTTON + 2.0 * CLUSTER_PAD;

    let room_with =
        |cluster_w: f32, jump_w: f32| (budget.strip_w - cluster_w - jump_w - budget.other_controls).max(0.0);
    let jump_min = strip::JUMP_ICON.min(budget.jump_full);
    let (tier, widths, width) = if budget.resting <= room_with(full_w, budget.jump_full) {
        (Tier::Full, full_widths, full_w)
    } else if room_with(compact_w, jump_min) >= MIN_TABS_COMPACT && compact_w <= budget.strip_w * 0.42 {
        (Tier::Compact, compact_widths, compact_w)
    } else if room_with(menu_w, jump_min) >= MIN_TABS_MENU {
        (Tier::Menu, Vec::new(), menu_w)
    } else {
        return empty_plan();
    };
    TopBarPlan { buttons, widths, tier, width, reserved: width + GAP_TO_JUMP }
}

/// Draw `plan` directly to the left of `place.jump_at` inside `place.band`.
pub(crate) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts, plan: &TopBarPlan, place: StripPlace) {
    if plan.tier == Tier::None || plan.width <= 0.0 {
        return;
    }
    let (y, h) = match look.theme.chrome {
        Some(_) => (place.band.y, place.band.h),
        None => (place.row_y, BUTTON),
    };
    let box_rect = Rect::new(place.jump_at.x - GAP_TO_JUMP - plan.width, y, plan.width, h);
    draw_at(s, look, fonts, plan, box_rect);
}

pub(super) fn draw_at(s: &mut Scene, look: &Look, fonts: &mut Fonts, plan: &TopBarPlan, box_rect: Rect) {
    let (fill, border, radius) = chrome::jump_style(look, box_rect);
    s.boxed(box_rect, fill, border, 1.0, radius);
    let btn_y = box_rect.y + (box_rect.h - BUTTON) / 2.0;
    if plan.tier == Tier::Menu {
        draw_overflow_button(s, look, plan.buttons.len(), Rect::new(box_rect.x + CLUSTER_PAD, btn_y, BUTTON, BUTTON));
        return;
    }
    let mut canvas = Canvas { s, look, fonts };
    let mut x = box_rect.x + CLUSTER_PAD;
    for (button, &w) in plan.buttons.iter().zip(&plan.widths) {
        let at = Rect::new(x, btn_y, w, BUTTON);
        draw_item(&mut canvas, button, at, plan.tier == Tier::Full);
        x += w + ITEM_GAP;
    }
}

pub(super) fn empty_plan() -> TopBarPlan {
    TopBarPlan { buttons: Vec::new(), widths: Vec::new(), tier: Tier::None, width: 0.0, reserved: 0.0 }
}

fn item_width(button: &QuickButton, show_group_label: bool, look: &Look, fonts: &mut Fonts) -> f32 {
    if !button.does.is_group() {
        return BUTTON;
    }
    if !show_group_label || button.name.is_empty() {
        return GROUP_COMPACT;
    }
    let size = look.ui_size * 12.0 / 13.0;
    let label_w = fonts.measure(Face::UiMedium, size, &button.name).min(MAX_GROUP_LABEL);
    (6.0 + ICON + 5.0 + label_w + 5.0 + 7.0 + 6.0).ceil()
}

fn cluster_width(widths: &[f32]) -> f32 {
    if widths.is_empty() {
        return 0.0;
    }
    let gaps = ITEM_GAP * widths.len().saturating_sub(1) as f32;
    2.0 * CLUSTER_PAD + widths.iter().sum::<f32>() + gaps
}

fn draw_item(c: &mut Canvas, button: &QuickButton, at: Rect, show_group_label: bool) {
    let is_group = button.does.is_group();
    let target = match (&button.placed, is_group) {
        (Placed::Action(id), true) => Target::QuickGroup(id.clone(), PressedAt::TopBar, at),
        _ => Target::QuickAction(button.placed.clone(), PressedAt::TopBar),
    };
    let hovered = c.look.hover.as_ref() == Some(&target);
    let ui = c.ui();
    let radius = chrome::strip_radius(c.look.theme);
    if button.lit && button.dimmed.is_none() {
        c.s.rect(at, over(ui.accent.with_alpha(0.22), ui.window), radius);
    } else if hovered {
        c.s.rect(at, ui.selected, radius);
    }
    let dimmed = button.dimmed.is_some();
    if is_group {
        draw_group_face(c, button, at, show_group_label, dimmed);
    } else {
        let icon_r = Rect::new(at.x + (at.w - ICON) / 2.0, at.y + (at.h - ICON) / 2.0, ICON, ICON);
        draw_action_look(c, &button.look, icon_r, dimmed);
    }
    c.s.hit_area(at, target, c.look.show(button.tip.clone()));
}

fn draw_group_face(c: &mut Canvas, button: &QuickButton, at: Rect, show_label: bool, dimmed: bool) {
    let icon_r = Rect::new(at.x + 6.0, at.y + (at.h - ICON) / 2.0, ICON, ICON);
    draw_action_look(c, &button.look, icon_r, dimmed);
    let ui = c.ui();
    let colour = if dimmed { ui.muted } else { ui.text };
    if show_label && !button.name.is_empty() {
        let text_x = icon_r.right() + 5.0;
        let text_w = (at.right() - 15.0 - text_x).max(0.0);
        let size = c.look.ui_size * 12.0 / 13.0;
        let fitted = c.fonts.fit_shown(Face::UiMedium, size, c.look.show(Said::AsSent(button.name.clone())), text_w);
        let base = baseline(c.fonts, Face::UiMedium, size, at.y, at.h);
        c.s.items.push(Item::Text {
            x: text_x,
            baseline: base,
            face: Face::UiMedium,
            size,
            spacing: 0.0,
            colour,
            text: fitted,
        });
    }
    draw_caret_down(c.s, at.right() - 7.5, at.y + at.h / 2.0 + 0.5, if dimmed { ui.muted } else { ui.label });
}

fn draw_overflow_button(s: &mut Scene, look: &Look, count: usize, at: Rect) {
    let target = Target::MoreActions(MoreAnchor::TopBar, at);
    let hovered = look.hover.as_ref() == Some(&target);
    let ui = &look.theme.ui;
    if hovered {
        s.rect(at, ui.selected, chrome::strip_radius(look.theme));
    }
    let colour = if hovered { ui.text } else { ui.label };
    let icon = Rect::new(at.x + (at.w - ICON) / 2.0, at.y + (at.h - ICON) / 2.0, ICON, ICON);
    draw_glyph(s, Glyph::Bolt, icon, colour);
    s.hit_area(at, target, look.show(Said::AsSent(format!("Top bar quick actions ({count})"))));
}
