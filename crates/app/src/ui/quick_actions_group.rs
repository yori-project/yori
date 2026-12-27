//! Drawing quick action group vertical dropdowns (from pane bars and sidebar
//! rows) and flyout submenus (beside `+`, `⚡`, and `···` menus), plus the
//! group `▾` caret and submenu `›` chevron indicators (M5v Q13).

use super::canvas::Canvas;
use super::menu_look::{self, Lit};
use super::quick_actions::draw_action_look;
use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::language::Said;
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{GroupFlyout, GroupMenu, PressedAt, QuickButton};

/// Something clickable or hoverable inside a group dropdown or flyout submenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupHit {
    /// A sub-action row in a top-level group dropdown (index + fingerprint).
    Item(usize, u64),
    /// The top-level group dropdown card or its hover bridge.
    Card,
    /// Outside a pinned top-level group dropdown: closes it.
    Outside,
    /// A sub-action row in a `+` / `⚡` / `···` group flyout submenu (index + fingerprint).
    FlyoutItem(usize, u64),
    /// The flyout card or its horizontal hover bridge.
    FlyoutCard,
}

const MIN_WIDTH: f32 = 132.0;
const MAX_WIDTH: f32 = 260.0;
const ROW: f32 = 32.0;
const HEADER: f32 = 24.0;
const PAD: f32 = 6.0;
const GAP: f32 = 4.0;
const EDGE: f32 = 8.0;

/// Draw a small crisp `▾` caret centred at `(cx, cy)`.
pub(crate) fn draw_caret_down(s: &mut Scene, cx: f32, cy: f32, colour: Rgba) {
    s.line((cx - 2.5, cy - 1.2), (cx, cy + 1.5), super::files::STROKE, colour);
    s.line((cx, cy + 1.5), (cx + 2.5, cy - 1.2), super::files::STROKE, colour);
}

/// Draw a crisp `›` submenu chevron centred at `(cx, cy)`.
pub(crate) fn draw_chevron_right(s: &mut Scene, cx: f32, cy: f32, colour: Rgba) {
    s.line((cx - 2.0, cy - 3.5), (cx + 2.0, cy), super::files::STROKE, colour);
    s.line((cx + 2.0, cy), (cx - 2.0, cy + 3.5), super::files::STROKE, colour);
}

/// Draw an open top-level quick action group dropdown anchored at `menu.anchor`.
pub(crate) fn draw_group_menu(s: &mut Scene, w: &Workspace, menu: &GroupMenu, look: &Look, fonts: &mut Fonts) {
    let rows = w.group_buttons(&menu.id, &menu.at);
    if rows.is_empty() {
        return;
    }
    let (ww, wh) = s.size;
    if menu.pinned {
        s.unnamed_area(Rect::new(0.0, 0.0, ww, wh), Target::GroupMenu(GroupHit::Outside));
    }
    let title = w.group_label(&menu.id).unwrap_or_default();
    let head = if title.is_empty() { 0.0 } else { HEADER };
    let width = card_width(fonts, look, &title, &rows);
    let height = PAD + head + rows.len() as f32 * ROW + PAD;
    let card = group_card_rect(menu, Size { w: ww, h: wh }, Size { w: width, h: height });
    let bridge = vertical_bridge(menu.anchor, card);
    s.unnamed_area(bridge, Target::GroupMenu(GroupHit::Card));
    let selected = w.group_menu_selected_index(&rows);
    let mut canvas = Canvas { s, look, fonts };
    let spec = CardSpec { card, title: &title, rows: &rows, selected, is_flyout: false };
    draw_card_contents(&mut canvas, &spec);
}

/// Where a group flyout submenu is drawn beside its parent menu card.
pub(crate) struct FlyoutContext<'a> {
    pub flyout: &'a GroupFlyout,
    pub parent_card: Rect,
    pub at: &'a PressedAt,
}

/// Draw an open group flyout submenu beside `ctx.parent_card` (inside `+`, `⚡`,
/// or `···`).
pub(crate) fn draw_flyout_card(s: &mut Scene, w: &Workspace, ctx: &FlyoutContext<'_>, look: &Look, fonts: &mut Fonts) {
    let rows = w.group_buttons(&ctx.flyout.id, ctx.at);
    if rows.is_empty() {
        return;
    }
    let (ww, wh) = s.size;
    let title = w.group_label(&ctx.flyout.id).unwrap_or_default();
    let head = if title.is_empty() { 0.0 } else { HEADER };
    let width = card_width(fonts, look, &title, &rows);
    let height = PAD + head + rows.len() as f32 * ROW + PAD;
    let card =
        flyout_card_rect(ctx.parent_card, ctx.flyout.row_rect, Size { w: ww, h: wh }, Size { w: width, h: height });
    let bridge = horizontal_bridge(ctx.parent_card, ctx.flyout.row_rect, card);
    s.unnamed_area(bridge, Target::GroupMenu(GroupHit::FlyoutCard));
    let selected = ctx.flyout.selected_index(&rows);
    let mut canvas = Canvas { s, look, fonts };
    let spec = CardSpec { card, title: &title, rows: &rows, selected, is_flyout: true };
    draw_card_contents(&mut canvas, &spec);
}

fn card_width(fonts: &mut Fonts, look: &Look, title: &str, rows: &[QuickButton]) -> f32 {
    let base = look.ui_size;
    let mut widest = rows.iter().map(|b| fonts.measure(Face::UiMedium, base, &b.name) + 58.0).fold(0.0_f32, f32::max);
    if !title.is_empty() {
        let small = base * 11.0 / 13.0;
        let upper = title.to_uppercase();
        let tw = fonts.measure_spaced(Face::UiSemibold, small, menu_look::LETTER_SPACING, &upper) + 32.0;
        widest = widest.max(tw);
    }
    widest.ceil().clamp(MIN_WIDTH, MAX_WIDTH)
}

struct CardSpec<'a> {
    card: Rect,
    title: &'a str,
    rows: &'a [QuickButton],
    selected: Option<usize>,
    is_flyout: bool,
}

fn draw_card_contents(c: &mut Canvas, spec: &CardSpec<'_>) {
    let ui = c.ui();
    menu_look::card(c.s, ui, spec.card);
    let card_hit = if spec.is_flyout { GroupHit::FlyoutCard } else { GroupHit::Card };
    c.s.unnamed_area(spec.card, Target::GroupMenu(card_hit));
    let inner = spec.card.x + PAD;
    let room = spec.card.w - 2.0 * PAD;
    let mut y = spec.card.y + PAD;
    if !spec.title.is_empty() {
        let header_text = spec.title.to_uppercase();
        let small = c.look.ui_size * 11.0 / 13.0;
        let fitted = c.fonts.fit_spaced(
            Face::UiSemibold,
            (small, menu_look::LETTER_SPACING),
            c.look.show(Said::AsSent(header_text)),
            room - 16.0,
        );
        menu_look::label(c.s, c.look, c.fonts, Rect::new(inner + 8.0, y, 0.0, HEADER), fitted);
        y += HEADER;
    }
    for (i, button) in spec.rows.iter().enumerate() {
        let fp = button.fingerprint();
        let hit = if spec.is_flyout { GroupHit::FlyoutItem(i, fp) } else { GroupHit::Item(i, fp) };
        let row = Rect::new(inner, y, room, ROW);
        let item = ItemRow { row, button, target: Target::GroupMenu(hit), is_sel: spec.selected == Some(i) };
        draw_item_row(c, &item);
        y += ROW;
    }
}

struct ItemRow<'a> {
    row: Rect,
    button: &'a QuickButton,
    target: Target,
    is_sel: bool,
}

fn draw_item_row(c: &mut Canvas, item: &ItemRow<'_>) {
    let (row, button, is_sel) = (item.row, item.button, item.is_sel);
    let ui = c.ui();
    let base = c.look.ui_size;
    let hovered = c.look.hover.as_ref() == Some(&item.target);
    let dimmed = button.dimmed.is_some();
    menu_look::row(c.s, ui, row, Lit::of(!dimmed && is_sel, !dimmed && hovered));
    let icon = Rect::new(row.x + 8.0, row.y + (ROW - 16.0) / 2.0, 16.0, 16.0);
    draw_action_look(c, &button.look, icon, dimmed);
    let right = row.right() - 8.0;
    let colour = if dimmed {
        ui.muted.with_alpha(0.55)
    } else if is_sel || hovered {
        ui.text
    } else {
        ui.secondary
    };
    let label = c.fonts.fit(Face::UiMedium, base, &button.name, (right - icon.right() - 10.0).max(0.0));
    let b = baseline(c.fonts, Face::UiMedium, base, row.y, ROW);
    c.s.items.push(Item::Text {
        x: icon.right() + 10.0,
        baseline: b,
        face: Face::UiMedium,
        size: base,
        spacing: 0.0,
        colour,
        text: c.look.show(Said::AsSent(label)),
    });
    c.s.hit_area(row, item.target.clone(), c.look.show(button.tip.clone()));
}

#[derive(Clone, Copy)]
struct Size {
    w: f32,
    h: f32,
}

fn group_card_rect(menu: &GroupMenu, win: Size, card: Size) -> Rect {
    let x = match menu.at {
        PressedAt::PaneBar(_) | PressedAt::TopBar => {
            (menu.anchor.right() - card.w).min(win.w - card.w - EDGE).max(EDGE)
        }
        _ => menu.anchor.x.min(win.w - card.w - EDGE).max(EDGE),
    };
    let below = menu.anchor.bottom() + GAP;
    let y = if below + card.h + EDGE <= win.h { below } else { (menu.anchor.y - GAP - card.h).max(EDGE) };
    Rect::new(x.round(), y.round(), card.w, card.h)
}

fn flyout_card_rect(parent: Rect, row: Rect, win: Size, card: Size) -> Rect {
    let right_x = parent.right() + GAP;
    let x = if right_x + card.w + EDGE <= win.w { right_x } else { (parent.x - GAP - card.w).max(EDGE) };
    let y = (row.y - PAD).min(win.h - card.h - EDGE).max(EDGE);
    Rect::new(x.round(), y.round(), card.w, card.h)
}

/// Invisible bridge covering the vertical gap between trigger button `anchor`
/// and dropdown `card` so moving down into the list never closes hover-open.
fn vertical_bridge(anchor: Rect, card: Rect) -> Rect {
    let x = anchor.x.min(card.x);
    let right = anchor.right().max(card.right());
    let (top, bottom) = if card.y >= anchor.bottom() { (anchor.bottom(), card.y) } else { (card.bottom(), anchor.y) };
    Rect::new(x, top.min(bottom), (right - x).max(1.0), (bottom - top).abs().max(1.0))
}

/// Invisible bridge covering the horizontal gap between `parent` card and
/// `flyout` card over their vertical overlap.
fn horizontal_bridge(parent: Rect, row: Rect, flyout: Rect) -> Rect {
    let (left, right) =
        if flyout.x >= parent.right() { (parent.right(), flyout.x) } else { (flyout.right(), parent.x) };
    let top = row.y.min(flyout.y);
    let bottom = row.bottom().max(flyout.bottom());
    Rect::new(left.min(right), top, (right - left).abs().max(1.0), (bottom - top).max(1.0))
}
