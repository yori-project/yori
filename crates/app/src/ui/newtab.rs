//! The new-tab menu (app-agents.md, M5v Q7): from the strip's `+` or
//! `tab.new-menu`, grouped `QUICK ACTIONS · <MACHINE>` above `NEW TAB`
//! (Terminal + installed catalog agents, numbered 1–9 skipping Terminal and
//! dimmed items), followed by a divider and `Customise quick actions…`.

use super::canvas::Canvas;
use super::menu_look::{self, Lit};
use super::quick_actions::draw_action_look;
use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::language::messages::{browser, commands, sidebar};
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

#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what
fn text(
    s: &mut Scene,
    fonts: &Fonts,
    face: Face,
    size: f32,
    x: f32,
    y: f32,
    h: f32,
    colour: crate::model::theme::Rgba,
    t: Shown,
) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t,
    });
}

/// Draw `menu` over everything under the strip's `+` (or the strip's right
/// end), with its hits on top: a click on a row picks it, a click outside
/// closes it.
pub fn draw(s: &mut Scene, w: &Workspace, menu: &NewTabMenu, look: &Look, fonts: &mut Fonts) {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let small = base * 11.0 / 13.0;
    let (ww, wh) = s.size;
    s.unnamed_area(Rect::new(0.0, 0.0, ww, wh), Target::NewTabOutside);
    let rows = w.new_tab_rows(&menu.machine);
    let selected = Workspace::new_tab_selected_index(menu, &rows);
    let show_agents = w.quick_actions.file.surfaces.show_detected_agents;
    let looking = show_agents && w.installs.looking(&menu.machine);
    let has_agents = rows.iter().any(|r| matches!(r.kind, NewTabRowKind::Agent(_)));
    let note = show_agents && (looking || !has_agents);

    let dividers = rows.iter().filter(|r| r.divided).count();
    let headers = rows.iter().filter(|r| r.section.is_some()).count();
    let height = PAD
        + headers as f32 * HEADER
        + dividers as f32 * DIVIDER
        + rows.len() as f32 * ROW
        + if note { ROW } else { 0.0 }
        + PAD;
    let anchor = s.new_tab.unwrap_or(Rect::new(ww - WIDTH - 8.0, 8.0, 26.0, 26.0));
    let x = anchor.x.min(ww - WIDTH - 8.0).max(8.0);
    let y = (anchor.bottom() + 6.0).min(wh - height - 8.0).max(8.0);
    let card = Rect::new(x.round(), y.round(), WIDTH, height);
    menu_look::card(s, ui, card);
    s.unnamed_area(card, Target::NewTabCard);

    let machine = w.machines.get(&menu.machine).map(|m| m.name.clone()).unwrap_or_default();
    let mut canvas = Canvas { s, look, fonts };
    let opts = RowsLayout { card, small, note, looking, machine: &machine, selected };
    draw_rows(&mut canvas, &rows, &opts);
    if let Some(flyout) = &menu.flyout {
        let at = crate::model::workspace::quick_actions::PressedAt::NewTabMenu(menu.machine.clone());
        let ctx = super::quick_actions_group::FlyoutContext { flyout, parent_card: card, at: &at };
        super::quick_actions_group::draw_flyout_card(s, w, &ctx, look, fonts);
    }
}

struct RowsLayout<'a> {
    card: Rect,
    small: f32,
    note: bool,
    looking: bool,
    machine: &'a str,
    selected: Option<usize>,
}

fn draw_rows(canvas: &mut Canvas, rows: &[NewTabRow], opts: &RowsLayout<'_>) {
    let ui = canvas.ui();
    let inner = opts.card.x + PAD;
    let room = WIDTH - 2.0 * PAD;
    let mut y = opts.card.y + PAD;
    let mut note_drawn = false;
    for (i, item) in rows.iter().enumerate() {
        if matches!(item.kind, NewTabRowKind::Customise) && opts.note && !note_drawn {
            draw_note(canvas, Rect::new(inner, y, room, ROW), opts.small, opts.looking, opts.machine);
            y += ROW;
            note_drawn = true;
        }
        if item.divided {
            let mid = (y + DIVIDER / 2.0).round();
            canvas.s.rect(Rect::new(inner + 8.0, mid, room - 16.0, 1.0), ui.dialog_border, 0.0);
            y += DIVIDER;
        }
        if let Some(section) = item.section {
            let machine = Theirs::name(opts.machine);
            let words = match section {
                NewTabSection::QuickActions => canvas.look.show(sidebar::quick_actions_on(machine)),
                NewTabSection::NewTab => canvas.look.show(commands::new_tab()),
                NewTabSection::NewTabOn => canvas.look.show(sidebar::new_tab_on(machine)),
            }
            .to_uppercase();
            let fitted =
                canvas.fonts.fit_spaced(Face::UiSemibold, (opts.small, menu_look::LETTER_SPACING), words, room - 16.0);
            menu_look::label(canvas.s, canvas.look, canvas.fonts, Rect::new(inner + 8.0, y, 0.0, HEADER), fitted);
            y += HEADER;
        }
        draw_row(canvas, Rect::new(inner, y, room, ROW), item, i, opts.selected == Some(i));
        y += ROW;
    }
}

fn draw_row(c: &mut Canvas, row: Rect, item: &NewTabRow, index: usize, selected: bool) {
    let ui = c.ui();
    let base = c.look.ui_size;
    let target = Target::NewTabItem(index, item.fingerprint());
    let hovered = c.look.hover.as_ref() == Some(&target);
    let dimmed = item.dimmed.is_some();
    menu_look::row(c.s, ui, row, Lit::of(selected, !dimmed && hovered));
    if matches!(item.kind, NewTabRowKind::Customise) {
        return draw_customise_row(c, row, target, selected || hovered);
    }
    let icon = Rect::new(row.x + 8.0, row.y + (ROW - 16.0) / 2.0, 16.0, 16.0);
    draw_row_icon(c, &item.kind, icon, dimmed);
    let right = draw_row_suffix(c, row, item);
    let colour = row_text_colour(ui, dimmed, selected || hovered);
    let shown = row_display_name(c.look, item);
    let name = c.fonts.fit_shown(Face::UiMedium, base, shown, (right - icon.right() - 10.0).max(0.0));
    text(c.s, c.fonts, Face::UiMedium, base, icon.right() + 10.0, row.y, ROW, colour, name);
    c.s.hit_area(row, target, row_hit_label(c.look, item));
}

fn row_display_name(look: &Look, item: &NewTabRow) -> Shown {
    match &item.kind {
        NewTabRowKind::Terminal => look.show(sidebar::terminal()),
        NewTabRowKind::Browser => look.show(browser::browser()),
        NewTabRowKind::Agent(e) => look.show(Theirs::name(&e.name)),
        NewTabRowKind::QuickAction(_) => look.show(Theirs::name(&item.name)),
        NewTabRowKind::Customise => look.show(sidebar::customise_quick_actions()),
    }
}

fn draw_customise_row(c: &mut Canvas, row: Rect, target: Target, lit: bool) {
    let ui = c.ui();
    let size = c.look.ui_size * 12.0 / 13.0;
    let colour = if lit { ui.text } else { ui.label };
    let words = c.look.show(sidebar::customise_quick_actions());
    let label = c.fonts.fit_shown(Face::Ui, size, words.clone(), (row.w - 28.0).max(0.0));
    text(c.s, c.fonts, Face::Ui, size, row.x + 8.0, row.y, ROW, colour, label);
    let (cx, cy) = (row.right() - 12.0, row.y + ROW / 2.0);
    c.s.line((cx - 2.0, cy - 3.5), (cx + 2.0, cy), super::files::STROKE, colour);
    c.s.line((cx + 2.0, cy), (cx - 2.0, cy + 3.5), super::files::STROKE, colour);
    c.s.hit_area(row, target, words);
}

fn draw_row_icon(c: &mut Canvas, kind: &NewTabRowKind, icon: Rect, dimmed: bool) {
    match kind {
        NewTabRowKind::QuickAction(button) => draw_action_look(c, &button.look, icon, dimmed),
        NewTabRowKind::Terminal => {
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
        text(c.s, c.fonts, Face::Ui, small, x, row.y, ROW, ui.label.with_alpha(0.75), shown);
        right = x - 8.0;
    }
    if !item.hint.is_empty() && item.says != "not installed" {
        let hw = c.fonts.measure(Face::Ui, small, item.hint);
        let x = right - hw;
        text(c.s, c.fonts, Face::Ui, small, x, row.y, ROW, ui.label, c.look.show(Said::AsSent(item.hint.to_string())));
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
    text(c.s, c.fonts, Face::Ui, small, at.x + 6.0, at.y, at.h, c.ui().label, words);
}
