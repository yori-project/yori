//! The strip and empty blocks share a menu. Inline menus stay beside their
//! button and scroll within the space left below it.

use super::canvas::{Canvas, Type};
use super::menu_look::{self, Lit};
use super::quick_actions::draw_action_look;
use super::scene::{Item, Look, Scene, Target};
use super::text::{Face, Fonts};
use crate::language::messages::{blocks, browser, commands, sidebar};
use crate::language::{Said, Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::workspace::quick_actions::{NewTabRow, NewTabRowKind, NewTabSection};
use crate::model::workspace::{NewTabMenu, Workspace};

/// The card's width.
pub const WIDTH: f32 = 272.0;
/// A row's height.
pub const ROW: f32 = 34.0;
/// The section header's height.
const HEADER: f32 = 26.0;
/// The card's padding.
const PAD: f32 = 6.0;
/// Room a 1 px divider takes.
const DIVIDER: f32 = 9.0;

/// Draw the menu below its trigger. A click outside closes it.
pub fn draw(s: &mut Scene, w: &Workspace, menu: &NewTabMenu, look: &Look, fonts: &mut Fonts) {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let small = base * 11.0 / 13.0;
    let (ww, wh) = s.size;
    s.unnamed_area(Rect::new(0.0, 0.0, ww, wh), Target::NewTabOutside);
    let rows = w.menu_rows(menu);
    let selected = Workspace::new_tab_selected_index(menu, &rows);
    let show_agents = menu.starts_tabs() && w.quick_actions.file.surfaces.show_detected_agents;
    let looking = show_agents && w.installs.looking(&menu.machine);
    let has_agents = rows.iter().any(|r| matches!(r.kind, NewTabRowKind::Agent(_)));
    let note = show_agents && (looking || !has_agents);

    let heights: Vec<_> = rows.iter().map(|row| row_height(row, note)).collect();
    let height = 2.0 * PAD + heights.iter().sum::<f32>().max(ROW);
    let card = menu_card(s, menu, height);
    menu_look::card(s, ui, card);
    s.unnamed_area(card, Target::NewTabCard);

    let machine = w.machines.get(&menu.machine).map(|m| m.name.clone()).unwrap_or_default();
    let mut canvas = Canvas { s, look, fonts };
    let opts = RowsLayout { card, small, note, looking, machine: &machine, selected };
    let offset = scroll_offset(&heights, menu.top, selected, card.h - 2.0 * PAD);
    if rows.is_empty() {
        let words = canvas.look.show(blocks::no_running_agents());
        let at = card.inset(PAD, PAD + 8.0, PAD, PAD + 8.0);
        canvas.fitted_shown(at, Type { face: Face::Ui, size: base, colour: ui.secondary }, words);
    } else {
        draw_rows(&mut canvas, &rows, &opts, offset);
        draw_scrollbar(&mut canvas, card, height, offset);
    }
    if let Some(flyout) = &menu.flyout {
        let at = crate::model::workspace::quick_actions::PressedAt::NewTabMenu(menu.machine.clone());
        let ctx = super::quick_actions_group::FlyoutContext { flyout, parent_card: card, at: &at };
        super::quick_actions_group::draw_flyout_card(s, w, &ctx, look, fonts);
    }
}

fn draw_scrollbar(c: &mut Canvas, card: Rect, height: f32, offset: f32) {
    if height <= card.h {
        return;
    }
    let track = card.h - 2. * PAD;
    let thumb = (track * track / (height - 2. * PAD)).max(12.);
    let y = card.y + PAD + (track - thumb) * offset / (height - card.h);
    c.s.rect(Rect::new(card.right() - 5., y, 3., thumb), c.ui().muted, 1.5);
}

fn row_height(row: &NewTabRow, note: bool) -> f32 {
    let header = if row.section.is_some() { HEADER } else { 0. };
    let divider = if row.divided { DIVIDER } else { 0. };
    let extra = if note && matches!(row.kind, NewTabRowKind::Customise) { ROW } else { 0. };
    ROW + header + divider + extra
}

fn menu_card(s: &Scene, menu: &NewTabMenu, height: f32) -> Rect {
    let (ww, wh) = s.size;
    let inline = menu.anchor();
    let anchor = inline.or(s.new_tab).unwrap_or(Rect::new(ww - WIDTH - 8., 8., 26., 26.));
    let x = anchor.x.min(ww - WIDTH - 8.).max(8.);
    let below = anchor.bottom() + 6.;
    let least = if inline.is_some() { height.min(ROW * 3.) } else { height };
    let y = below.min(wh - least - 8.).max(8.);
    Rect::new(x.round(), y.round(), WIDTH, height.min((wh - y - 8.).max(0.)))
}

fn scroll_offset(heights: &[f32], top: Option<usize>, selected: Option<usize>, room: f32) -> f32 {
    let height = heights.iter().sum::<f32>();
    let max = (height - room).max(0.);
    if let Some(first) = top {
        return heights.iter().take(first).sum::<f32>().min(max);
    }
    let end = heights.iter().take(selected.map_or(0, |i| i + 1)).sum::<f32>();
    (end - room).clamp(0., max)
}

struct RowsLayout<'a> {
    card: Rect,
    small: f32,
    note: bool,
    looking: bool,
    machine: &'a str,
    selected: Option<usize>,
}

fn draw_rows(canvas: &mut Canvas, rows: &[NewTabRow], opts: &RowsLayout<'_>, offset: f32) {
    let ui = canvas.ui();
    let inner = opts.card.x + PAD;
    let room = WIDTH - 2.0 * PAD;
    let inside = opts.card.inset(PAD, 0., PAD, 0.);
    let mut y = inside.y - offset;
    let previous = canvas.s.clip_now();
    canvas.s.items.push(Item::Clip(Some(inside)));
    for (i, item) in rows.iter().enumerate() {
        if y >= inside.bottom() {
            break;
        }
        let height = row_height(item, opts.note);
        if y + height <= inside.y {
            y += height;
            continue;
        }
        if matches!(item.kind, NewTabRowKind::Customise) && opts.note {
            draw_note(canvas, Rect::new(inner, y, room, ROW), opts.small, opts.looking, opts.machine);
            y += ROW;
        }
        if item.divided {
            let mid = (y + DIVIDER / 2.0).round();
            canvas.s.rect(Rect::new(inner + 8.0, mid, room - 16.0, 1.0), ui.dialog_border, 0.0);
            y += DIVIDER;
        }
        if let Some(section) = item.section {
            draw_section(canvas, Rect::new(inner + 8., y, room - 16., HEADER), opts, section);
            y += HEADER;
        }
        let row = Rect::new(inner, y, room, ROW);
        if let Some(hit) = super::scene::clip(row, inside) {
            draw_row(canvas, (row, hit), item, i, opts.selected == Some(i));
        }
        y += ROW;
    }
    canvas.s.items.push(Item::Clip(previous));
}

fn draw_section(c: &mut Canvas, at: Rect, opts: &RowsLayout<'_>, section: NewTabSection) {
    let machine = Theirs::name(opts.machine);
    let words = match section {
        NewTabSection::OpenTabs => c.look.show(blocks::open_tabs()),
        NewTabSection::QuickActions => c.look.show(sidebar::quick_actions_on(machine)),
        NewTabSection::NewTab => c.look.show(commands::new_tab()),
        NewTabSection::NewTabOn => c.look.show(sidebar::new_tab_on(machine)),
    }
    .to_uppercase();
    let fitted = c.fonts.fit_spaced(Face::UiSemibold, (opts.small, menu_look::LETTER_SPACING), words, at.w);
    menu_look::label(c.s, c.look, c.fonts, at, fitted);
}

fn draw_row(c: &mut Canvas, (row, hit): (Rect, Rect), item: &NewTabRow, index: usize, selected: bool) {
    let ui = c.ui();
    let base = c.look.ui_size;
    let target = Target::NewTabItem(index, item.fingerprint());
    let hovered = c.look.hover.as_ref() == Some(&target);
    let dimmed = item.dimmed.is_some();
    menu_look::row(c.s, ui, row, Lit::of(selected, !dimmed && hovered));
    if matches!(item.kind, NewTabRowKind::Customise) {
        draw_customise_row(c, row, selected || hovered);
        c.s.hit_area(hit, target, row_hit_label(c.look, item));
        return;
    }
    let icon = Rect::new(row.x + 8.0, row.y + (ROW - 16.0) / 2.0, 16.0, 16.0);
    draw_row_icon(c, &item.kind, icon, dimmed);
    let right = draw_row_suffix(c, row, item);
    let colour = row_text_colour(ui, dimmed, selected || hovered);
    let shown = row_display_name(c.look, item);
    let name = c.fonts.fit_shown(Face::UiMedium, base, shown, (right - icon.right() - 10.0).max(0.0));
    c.text(Rect { x: icon.right() + 10., ..row }, Type { face: Face::UiMedium, size: base, colour }, name);
    c.s.hit_area(hit, target, row_hit_label(c.look, item));
}

fn row_display_name(look: &Look, item: &NewTabRow) -> Shown {
    match &item.kind {
        NewTabRowKind::Existing(_) => look.show(Theirs::name(&item.name)),
        NewTabRowKind::Terminal => look.show(sidebar::terminal()),
        NewTabRowKind::Browser => look.show(browser::browser()),
        NewTabRowKind::Agent(e) => look.show(Theirs::name(&e.name)),
        NewTabRowKind::QuickAction(_) => look.show(Theirs::name(&item.name)),
        NewTabRowKind::Customise => look.show(sidebar::customise_quick_actions()),
    }
}

fn draw_customise_row(c: &mut Canvas, row: Rect, lit: bool) {
    let ui = c.ui();
    let size = c.look.ui_size * 12.0 / 13.0;
    let colour = if lit { ui.text } else { ui.label };
    let words = c.look.show(sidebar::customise_quick_actions());
    let label = c.fonts.fit_shown(Face::Ui, size, words, (row.w - 28.0).max(0.0));
    c.text(Rect { x: row.x + 8., ..row }, Type { face: Face::Ui, size, colour }, label);
    let (cx, cy) = (row.right() - 12.0, row.y + ROW / 2.0);
    c.s.line((cx - 2.0, cy - 3.5), (cx + 2.0, cy), super::files::STROKE, colour);
    c.s.line((cx + 2.0, cy), (cx - 2.0, cy + 3.5), super::files::STROKE, colour);
}

fn draw_row_icon(c: &mut Canvas, kind: &NewTabRowKind, icon: Rect, dimmed: bool) {
    match kind {
        NewTabRowKind::QuickAction(button) => draw_action_look(c, &button.look, icon, dimmed),
        NewTabRowKind::Existing(crate::model::workspace::BlockChoice::Search) => {
            super::scene::magnifier(c.s, icon.x, icon.y, icon.w, c.ui().label);
        }
        NewTabRowKind::Existing(_) | NewTabRowKind::Terminal => {
            super::panebar::icons::terminal_icon(c.s, icon.x + 8.0, icon.y + 8.0, 15.0, c.ui().label);
        }
        NewTabRowKind::Browser => {
            super::panebar::icons::globe_icon(c.s, icon.x + 8.0, icon.y + 8.0, 15.0, c.ui().label);
        }
        NewTabRowKind::Agent(e) => super::scene::mark(c.s, c.fonts, c.look, &e.mark, icon),
        NewTabRowKind::Customise => {}
    }
}

fn draw_row_suffix(c: &mut Canvas, row: Rect, item: &NewTabRow) -> f32 {
    let ui = c.ui();
    let small = c.look.ui_size * 11.0 / 13.0;
    let mut right = row.right() - 7.0;
    let is_group = matches!(&item.kind, NewTabRowKind::QuickAction(b) if b.does.is_group());
    if is_group {
        let colour = if item.dimmed.is_some() { ui.muted.with_alpha(0.55) } else { ui.label };
        super::quick_actions_group::draw_chevron_right(c.s, row.right() - 12.0, row.y + ROW / 2.0, colour);
        right = row.right() - 22.0;
    } else if !item.key.is_empty() {
        right = menu_look::keycap(c.s, c.look, c.fonts, Rect::new(right, row.y + ROW / 2.0, 0.0, 0.0), &item.key) - 6.0;
    } else if !item.says.is_empty() {
        let sw = c.fonts.measure(Face::Ui, small, &item.says);
        let x = right - sw;
        let shown = c.look.show(Said::AsSent(item.says.clone()));
        c.text(Rect { x, ..row }, Type { face: Face::Ui, size: small, colour: ui.label.with_alpha(0.75) }, shown);
        right = x - 8.0;
    }
    if !item.hint.is_empty() && item.says != "not installed" {
        let hw = c.fonts.measure(Face::Ui, small, item.hint);
        let x = right - hw;
        let hint = c.look.show(Said::AsSent(item.hint.to_string()));
        c.text(Rect { x, ..row }, Type { face: Face::Ui, size: small, colour: ui.label }, hint);
        right = x - 8.0;
    }
    right
}

fn row_text_colour(ui: &crate::model::theme::UiColours, dimmed: bool, lit: bool) -> crate::model::theme::Rgba {
    if dimmed {
        ui.muted.with_alpha(0.55)
    } else if lit {
        ui.text
    } else {
        ui.secondary
    }
}

fn row_hit_label(look: &Look, item: &NewTabRow) -> Shown {
    match &item.kind {
        NewTabRowKind::QuickAction(b) => look.show(b.tip.clone()),
        NewTabRowKind::Existing(_) => row_display_name(look, item),
        NewTabRowKind::Terminal => look.show(sidebar::new_terminal_tab()),
        NewTabRowKind::Browser => look.show(browser::browser()),
        NewTabRowKind::Agent(e) => look.show(sidebar::agent(Theirs::name(&e.name))),
        NewTabRowKind::Customise => look.show(sidebar::customise_quick_actions()),
    }
}

fn draw_note(c: &mut Canvas, at: Rect, small: f32, looking: bool, machine: &str) {
    let machine = Theirs::name(machine);
    let words = if looking { sidebar::looking_for_agents(machine) } else { sidebar::no_agents_found(machine) };
    let words = c.fonts.fit_shown(Face::Ui, small, c.look.show(words), at.w - 12.0);
    c.text(Rect { x: at.x + 6., ..at }, Type { face: Face::Ui, size: small, colour: c.ui().label }, words);
}
