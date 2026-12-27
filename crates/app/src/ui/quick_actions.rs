//! Drawing quick actions across surfaces: the 16 bundled snippet glyphs,
//! any [`ActionLook`] (glyph + tint, custom SVG/PNG, catalog mark, panel,
//! extension initial, built-in), the `···` overflow glyph, and the sidebar
//! row's `···` overflow popover.

use super::canvas::Canvas;
use super::files::{code_icon, copy_icon, folder_icon, pin_icon, terminal_icon};
use super::menu_look::{self, Lit};
use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::language::{Said, Theirs};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Builtin, Glyph, Panel, Shape};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{ActionLook, MoreMenu, MoreRow};

/// Something clickable inside the open `···` quick-actions popover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoreHit {
    /// A row by index and fingerprint (guards clicks against reloads).
    Item(usize, u64),
    /// The card itself.
    Card,
    /// Outside the card: closes it.
    Outside,
}

/// Width of the `···` overflow popover card.
const MORE_WIDTH: f32 = 248.0;
/// Height of one row in the `···` popover.
const MORE_ROW: f32 = 32.0;
/// Card inner padding.
const PAD: f32 = 6.0;
/// Room a divider takes.
const DIVIDER: f32 = 9.0;
/// Minimum margin from window edges.
const EDGE: f32 = 8.0;

/// Draw one of the 16 bundled [`Glyph`]s scaled from its 24-unit grid into `r`
/// in `colour`.
pub(crate) fn draw_glyph(s: &mut Scene, glyph: Glyph, r: Rect, colour: Rgba) {
    let k = r.w.min(r.h) / 24.0;
    let ox = r.x + (r.w - 24.0 * k) / 2.0;
    let oy = r.y + (r.h - 24.0 * k) / 2.0;
    let at = |(px, py): (f32, f32)| (ox + px * k, oy + py * k);
    let stroke = super::files::STROKE;
    for shape in glyph.shapes() {
        match *shape {
            Shape::Line(pts) => {
                for pair in pts.windows(2) {
                    s.line(at(pair[0]), at(pair[1]), stroke, colour);
                }
            }
            Shape::Closed(pts) => {
                for i in 0..pts.len() {
                    s.line(at(pts[i]), at(pts[(i + 1) % pts.len()]), stroke, colour);
                }
            }
            Shape::Ring((cx, cy), rad) => {
                let (cx, cy, rad) = (ox + cx * k, oy + cy * k, rad * k);
                let out = rad + stroke / 2.0;
                s.boxed(Rect::new(cx - out, cy - out, 2.0 * out, 2.0 * out), Rgba::default(), colour, stroke, out);
            }
            Shape::Rounded((x, y), (w, h), rad) => {
                s.boxed(Rect::new(ox + x * k, oy + y * k, w * k, h * k), Rgba::default(), colour, stroke, rad * k);
            }
        }
    }
}

/// Draw a parsed custom SVG/PNG icon inside `icon`.
pub(in crate::ui) fn draw_user_icon(c: &mut Canvas, svg: &crate::model::icon::Icon, icon: Rect, dimmed: bool) {
    let alpha = if dimmed { 0.42 } else { 1.0 };
    c.s.items.push(Item::Svg { rect: icon, svg: svg.clone(), dulled: dimmed, alpha });
}

/// Draw `look` inside `icon` (`14×14` or `16×16`), dulled when `dimmed`.
pub(in crate::ui) fn draw_action_look(c: &mut Canvas, look: &ActionLook, icon: Rect, dimmed: bool) {
    let ui = c.ui();
    let alpha = if dimmed { 0.42 } else { 1.0 };
    let radius = (icon.w * 0.25).round().max(3.0);
    match look {
        ActionLook::Glyph(glyph, tint) => draw_glyph_badge(c.s, *glyph, tint.colour(ui), icon, (alpha, radius)),
        ActionLook::File(svg) => {
            c.s.items.push(Item::Svg { rect: icon, svg: svg.clone(), dulled: dimmed, alpha });
        }
        ActionLook::Mark(mark) => {
            let shown = if dimmed { mark.dulled() } else { mark.clone() };
            super::scene::mark(c.s, c.fonts, c.look, &shown, icon);
        }
        ActionLook::Builtin(builtin) => draw_builtin(c.s, *builtin, icon, ui.secondary.with_alpha(alpha)),
        ActionLook::Pinned => {
            let pad = (icon.w - 12.0).max(0.0) / 2.0;
            pin_icon(c.s, icon.x + pad, icon.y + pad, icon.w.min(12.0), true, ui.secondary.with_alpha(alpha));
        }
        ActionLook::Folders | ActionLook::RemoteDesktop => {
            draw_quiet_panel_icon(c.s, look, icon, ui.secondary.with_alpha(alpha));
        }
        ActionLook::Panel(panel) => {
            let colour = ui.blue;
            c.s.boxed(icon, colour.with_alpha(0.14 * alpha), colour.with_alpha(0.34 * alpha), 1.0, radius);
            draw_panel_glyph(c.s, *panel, icon.inset(2.5, 2.5, 2.5, 2.5), colour.with_alpha(alpha));
        }
        ActionLook::Letter(ch) => draw_letter_badge(c, *ch, icon, alpha, radius),
    }
}

fn draw_glyph_badge(s: &mut Scene, glyph: Glyph, colour: Rgba, icon: Rect, (alpha, radius): (f32, f32)) {
    s.boxed(icon, colour.with_alpha(0.16 * alpha), colour.with_alpha(0.36 * alpha), 1.0, radius);
    draw_glyph(s, glyph, icon.inset(2.0, 2.0, 2.0, 2.0), colour.with_alpha(alpha));
}

fn draw_quiet_panel_icon(s: &mut Scene, look: &ActionLook, icon: Rect, colour: Rgba) {
    let sz = icon.w.min(12.0);
    if matches!(look, ActionLook::RemoteDesktop) {
        super::panebar::icons::monitor_icon(s, icon.x + icon.w / 2.0, icon.y + icon.h / 2.0, sz, colour);
    } else {
        folder_icon(s, icon.x + (icon.w - sz) / 2.0, icon.y + (icon.h - sz) / 2.0, sz, colour);
    }
}

fn draw_letter_badge(c: &mut Canvas, ch: char, icon: Rect, alpha: f32, radius: f32) {
    let colour = c.ui().purple;
    c.s.boxed(icon, colour.with_alpha(0.16 * alpha), colour.with_alpha(0.36 * alpha), 1.0, radius);
    let sz = (icon.h * 0.62).round().max(8.0);
    let text = ch.to_string();
    let tw = c.fonts.measure(Face::UiSemibold, sz, &text);
    let b = baseline(c.fonts, Face::UiSemibold, sz, icon.y, icon.h);
    c.s.items.push(Item::Text {
        x: icon.x + (icon.w - tw) / 2.0,
        baseline: b,
        face: Face::UiSemibold,
        size: sz,
        spacing: 0.0,
        colour: colour.with_alpha(alpha),
        text: c.look.show(Theirs::initials(text)),
    });
}

fn draw_builtin(s: &mut Scene, builtin: Builtin, r: Rect, colour: Rgba) {
    let sz = r.w.min(12.0);
    let (x, y) = (r.x + (r.w - sz) / 2.0, r.y + (r.h - sz) / 2.0);
    match builtin {
        Builtin::NewTerminal => terminal_icon(s, x, y, sz, colour),
        Builtin::OpenEditor => code_icon(s, x, y, sz, colour),
        Builtin::CopyPath => copy_icon(s, x, y, sz, colour),
        Builtin::PinToggle => pin_icon(s, x, y, sz, false, colour),
        Builtin::SplitDown => {
            s.boxed(Rect::new(x, y, sz, sz), Rgba::default(), colour, super::files::STROKE, 2.0);
            s.line((x, y + sz / 2.0), (x + sz, y + sz / 2.0), super::files::STROKE, colour);
        }
        Builtin::KeepTerminal => draw_glyph(s, Glyph::Shield, r, colour),
        Builtin::Find => super::scene::magnifier(s, x, y, sz, colour),
    }
}

fn draw_panel_glyph(s: &mut Scene, panel: Panel, r: Rect, colour: Rgba) {
    if panel == Panel::Folders {
        let sz = r.w.min(r.h);
        folder_icon(s, r.x + (r.w - sz) / 2.0, r.y + (r.h - sz) / 2.0, sz, colour);
        return;
    }
    if panel == Panel::RemoteDesktop {
        super::panebar::icons::monitor_icon(s, r.x + r.w / 2.0, r.y + r.h / 2.0, r.w.min(r.h), colour);
        return;
    }
    let glyph = match panel {
        Panel::Changes => Glyph::Git,
        Panel::Worktrees => Glyph::Package,
        Panel::History => Glyph::Refresh,
        Panel::Chat => Glyph::Eye,
        Panel::Agents => Glyph::Star,
        Panel::Settings => Glyph::Wrench,
        Panel::Folders | Panel::RemoteDesktop => unreachable!(),
    };
    draw_glyph(s, glyph, r, colour);
}

/// Three horizontal dots `···`, centred in `r`.
pub(crate) fn draw_dots(s: &mut Scene, r: Rect, colour: Rgba) {
    let cy = r.y + r.h / 2.0;
    let cx = r.x + r.w / 2.0;
    for dx in [-4.0, 0.0, 4.0] {
        s.dot(cx + dx, cy, 2.4, colour);
    }
}

/// Draw the open `···` or `⚡` overflow popover anchored near `menu.anchor`.
pub(crate) fn draw_more_menu(s: &mut Scene, w: &Workspace, menu: &MoreMenu, look: &Look, fonts: &mut Fonts) {
    let rows = w.more_menu_rows(&menu.from);
    if rows.is_empty() {
        return;
    }
    let ui = &look.theme.ui;
    let (ww, wh) = s.size;
    s.unnamed_area(Rect::new(0.0, 0.0, ww, wh), Target::MoreMenu(MoreHit::Outside));
    let has_footer = rows.iter().any(|r| matches!(r, MoreRow::Customise(_)));
    let height = PAD + rows.len() as f32 * MORE_ROW + if has_footer { DIVIDER } else { 0.0 } + PAD;
    let card = more_card_rect(menu, (ww, wh), height);
    menu_look::card(s, ui, card);
    s.unnamed_area(card, Target::MoreMenu(MoreHit::Card));

    let selected = w.more_menu_selected_index(&rows);
    let inner = card.x + PAD;
    let room = MORE_WIDTH - 2.0 * PAD;
    let mut y = card.y + PAD;
    let mut canvas = Canvas { s, look, fonts };
    for (i, item) in rows.iter().enumerate() {
        if matches!(item, MoreRow::Customise(_)) {
            let mid = (y + DIVIDER / 2.0).round();
            canvas.s.rect(Rect::new(inner + 8.0, mid, room - 16.0, 1.0), ui.dialog_border, 0.0);
            y += DIVIDER;
        }
        let row = Rect::new(inner, y, room, MORE_ROW);
        let target = Target::MoreMenu(MoreHit::Item(i, item.fingerprint()));
        let lit = selected == Some(i);
        match item {
            MoreRow::Action(button) => draw_more_action_row(&mut canvas, row, button, target, lit),
            MoreRow::Customise(_) => draw_more_customise_row(&mut canvas, row, item.name(), target, lit),
        }
        y += MORE_ROW;
    }
    if let Some(flyout) = &menu.flyout {
        let at = menu.from.pressed_at();
        let ctx = super::quick_actions_group::FlyoutContext { flyout, parent_card: card, at: &at };
        super::quick_actions_group::draw_flyout_card(s, w, &ctx, look, fonts);
    }
}

fn more_card_rect(menu: &MoreMenu, (ww, wh): (f32, f32), height: f32) -> Rect {
    let (x, y) = match menu.from {
        crate::model::workspace::quick_actions::MoreAnchor::Row(_) => (
            (menu.anchor.right() + 6.0).min(ww - MORE_WIDTH - EDGE).max(EDGE),
            menu.anchor.y.min(wh - height - EDGE).max(EDGE),
        ),
        crate::model::workspace::quick_actions::MoreAnchor::Pane(_)
        | crate::model::workspace::quick_actions::MoreAnchor::TopBar => (
            (menu.anchor.right() - MORE_WIDTH).min(ww - MORE_WIDTH - EDGE).max(EDGE),
            (menu.anchor.bottom() + 6.0).min(wh - height - EDGE).max(EDGE),
        ),
    };
    Rect::new(x.round(), y.round(), MORE_WIDTH, height)
}

fn draw_more_action_row(
    canvas: &mut Canvas,
    row: Rect,
    button: &crate::model::workspace::quick_actions::QuickButton,
    target: Target,
    is_sel: bool,
) {
    let ui = canvas.ui();
    let base = canvas.look.ui_size;
    let hovered = canvas.look.hover.as_ref() == Some(&target);
    let dimmed = button.dimmed.is_some();
    menu_look::row(canvas.s, ui, row, Lit::of(!dimmed && is_sel, !dimmed && hovered));
    let icon = Rect::new(row.x + 8.0, row.y + (MORE_ROW - 16.0) / 2.0, 16.0, 16.0);
    draw_action_look(canvas, &button.look, icon, dimmed);
    let colour = if dimmed {
        ui.muted.with_alpha(0.55)
    } else if is_sel || hovered {
        ui.text
    } else {
        ui.secondary
    };
    let right_pad = if button.does.is_group() { 24.0 } else { 8.0 };
    let label =
        canvas.fonts.fit(Face::UiMedium, base, &button.name, (row.right() - right_pad - icon.right() - 10.0).max(0.0));
    let b = baseline(canvas.fonts, Face::UiMedium, base, row.y, MORE_ROW);
    canvas.s.items.push(Item::Text {
        x: icon.right() + 10.0,
        baseline: b,
        face: Face::UiMedium,
        size: base,
        spacing: 0.0,
        colour,
        text: canvas.look.show(Said::AsSent(label)),
    });
    if button.does.is_group() {
        super::quick_actions_group::draw_chevron_right(canvas.s, row.right() - 12.0, row.y + MORE_ROW / 2.0, colour);
    }
    canvas.s.hit_area(row, target, canvas.look.show(button.tip.clone()));
}

fn draw_more_customise_row(canvas: &mut Canvas, row: Rect, name: &str, target: Target, is_sel: bool) {
    let ui = canvas.ui();
    let small = canvas.look.ui_size * 12.0 / 13.0;
    let hovered = canvas.look.hover.as_ref() == Some(&target);
    menu_look::row(canvas.s, ui, row, Lit::of(is_sel, hovered));
    let colour = if is_sel || hovered { ui.text } else { ui.label };
    let label = canvas.fonts.fit(Face::Ui, small, name, (row.w - 24.0).max(0.0));
    let b = baseline(canvas.fonts, Face::Ui, small, row.y, MORE_ROW);
    canvas.s.items.push(Item::Text {
        x: row.x + 8.0,
        baseline: b,
        face: Face::Ui,
        size: small,
        spacing: 0.0,
        colour,
        text: canvas.look.show(Said::AsSent(label)),
    });
    canvas.s.hit_area(row, target, canvas.look.show(Said::AsSent(name.to_string())));
}
