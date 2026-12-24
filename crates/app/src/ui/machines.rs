//! The settings tab's Machines section: this
//! machine first, read-only, then one card per machine this home dials,
//! in the sidebar's order. The cards are the Share dialog's (its card,
//! fields, buttons and "Remove" colours) holding the sidebar's rows (its
//! state dot, words and star); our own drawing (D12). Only the cards in view are
//! drawn; the section scrolls under the headings.

mod card;
mod forwards;
mod home_relay;
mod plan;
mod relay;
pub(crate) mod relay_warning;
mod this_machine;
mod version;

use super::scene::{Item, Look, Scene, Target, baseline, over};
use super::text::{Face, Fonts};
use crate::language::Shown;
use crate::language::Theirs;
use crate::language::messages::machines;
use crate::model::layout::Rect;
use crate::model::settings_width::{CARD_GAP, machine_card_columns};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use card::card;
pub(super) use plan::port_stays;
use plan::{Plan, plan};
use this_machine::{this_height, this_machine};

/// Inside a card.
const PAD: f32 = 16.0;
/// Between cards.
const GAP: f32 = CARD_GAP;
/// A field's height.
const FIELD: f32 = 30.0;
/// A line of small text.
const LINE: f32 = 18.0;
/// A detail row (its value one line).
const ROW: f32 = 28.0;
/// A small button's height.
pub(super) const BUTTON: f32 = 26.0;
/// The labels' column, when the card is wide enough for one.
const LABEL: f32 = 128.0;
/// Narrower than this inside, a card puts each label above its value.
const WIDE: f32 = 440.0;
/// A suggestion's height.
const CHIP: f32 = 24.0;
/// The name field's widest.
const NAME_FIELD: f32 = 280.0;
/// The SSH address field's widest.
const SSH_FIELD: f32 = 240.0;

/// What the Machines section draws on and with.
pub(super) struct Ink<'a> {
    pub(super) s: &'a mut Scene,
    pub(super) w: &'a Workspace,
    pub(super) look: &'a Look<'a>,
    pub(super) fonts: &'a mut Fonts,
}

#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what
fn text(
    s: &mut Scene,
    fonts: &Fonts,
    face: Face,
    size: f32,
    x: f32,
    y: f32,
    h: f32,
    colour: Rgba,
    t: impl Into<Shown>,
) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t.into(),
    });
}

/// [`wrap`], keeping where the words came from.
pub(crate) fn wrap_shown(fonts: &mut Fonts, face: Face, size: f32, words: &Shown, width: f32) -> Vec<Shown> {
    words.split(wrap(fonts, face, size, words.text(), width))
}

/// `t` broken into lines at most `width` wide, at spaces.
pub(crate) fn wrap(fonts: &mut Fonts, face: Face, size: f32, t: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in t.split(' ') {
        let tried = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && fonts.measure(face, size, &tried) > width {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        } else {
            line = tried;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.into_iter().map(|l| fonts.fit(face, size, &l, width)).collect()
}

/// A small pill button, right edge at `right`: its rect.
#[allow(clippy::too_many_arguments)] // a button: where, what it does, and how it looks
pub(super) fn button(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    right: f32,
    y: f32,
    label: impl Into<Shown>,
    target: Target,
    name: impl Into<Shown>,
    danger: bool,
) -> Rect {
    let ui = &look.theme.ui;
    let size = look.ui_size * 12.0 / 13.0;
    let label = label.into();
    let w = fonts.measure(Face::UiMedium, size, label.text()) + 20.0;
    let r = Rect::new(right - w, y, w, BUTTON);
    let hovered = look.hover.as_ref() == Some(&target);
    let fill = if hovered { ui.selected } else { over(ui.text.with_alpha(0.1), ui.pane) };
    let (fill, colour) = if danger { (ui.needs_you.with_alpha(0.12), ui.needs_you_text) } else { (fill, ui.secondary) };
    s.rect(r, fill, r.h / 2.0);
    text(s, fonts, Face::UiMedium, size, r.x + 10.0, r.y, r.h, colour, label);
    s.hit_area(r, target, name);
    r
}

/// A field's box with `shown` in it (the end of it, where the caret is,
/// while typed in), and its caret.
#[allow(clippy::too_many_arguments)] // a field: where, what, and how it looks
fn field(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    r: Rect,
    face: Face,
    shown: &str,
    placeholder: Shown,
    typing: bool,
    target: Target,
    name: Shown,
) {
    let ui = &look.theme.ui;
    let size = look.ui_size;
    let hovered = look.hover.as_ref() == Some(&target);
    let border = if typing {
        ui.accent
    } else if hovered {
        ui.button_border
    } else {
        ui.dialog_border
    };
    s.boxed(r, ui.field, border, 1.0, 10.0);
    let room = (r.w - 24.0).max(0.0);
    if shown.is_empty() {
        let p = fonts.fit_shown(face, size, placeholder, room);
        text(s, fonts, face, size, r.x + 10.0, r.y, r.h, ui.label, p);
    } else if typing {
        let visible = fonts.fit_tail(face, size, shown, room);
        text(s, fonts, face, size, r.x + 10.0, r.y, r.h, ui.text, look.show(Theirs::typed(visible)));
    } else {
        let visible = fonts.fit(face, size, shown, room);
        text(s, fonts, face, size, r.x + 10.0, r.y, r.h, ui.text, look.show(Theirs::typed(visible)));
    }
    if typing && look.focused {
        let w = if shown.is_empty() { 0.0 } else { fonts.measure(face, size, shown).min(room) };
        s.rect(Rect::new((r.x + 11.0 + w).round(), r.y + 7.0, 1.5, r.h - 14.0), ui.accent, 0.0);
    }
    s.hit_area(r, target, name);
}

/// The Machines section in `area` (under the headings, to the pane's
/// edges), its column `left`..`left + width`: scrolled by the section's
/// own offset, held within what there is; only the cards in view drawn.
/// The cards of the machines this home dials go in two columns where the
/// column is wide enough (the `RelayToggle` board), each as tall as the
/// tallest in its row.
pub(super) fn draw(ink: Ink, area: Rect, left: f32, width: f32) {
    let Ink { s, w, look, fonts } = ink;
    let ui = &look.theme.ui;
    let small = look.ui_size * 12.0 / 13.0;
    let cards = w.machine_cards();
    let columns = machine_card_columns(width);
    let card_w = (width - GAP * (columns - 1) as f32) / columns as f32;
    let mut plans: Vec<Plan> = cards.iter().map(|m| plan(w, look, fonts, m, card_w)).collect();
    let rows = rows_of(&mut plans, columns);
    let this_h = this_height(w, look, fonts, width);
    let intro =
        relay::intro(w, &plans).map(|t| wrap_shown(fonts, Face::Ui, small, &look.show(t), width)).unwrap_or_default();
    let lead_h = intro.len() as f32 * LINE + LINE + 8.0;
    let cards_top = this_h + GAP + lead_h;
    let total = cards_top + rows.iter().map(|h| h + GAP).sum::<f32>().max(LINE) + 12.0;
    let scroll = revealed(w, &plans, columns, (cards_top, w.machine_settings.scroll, area.h));
    let scroll = scroll.min((total - area.h).max(0.0)).max(0.0);
    s.machines_scroll = Some(scroll);
    s.items.push(Item::Clip(Some(area)));
    let hits_from = s.hits.len();
    let mut y = area.y - scroll;
    if y + this_h > area.y && y < area.bottom() {
        this_machine(s, w, look, fonts, left, y, width);
    }
    y += this_h + GAP;
    let lead = look.show(if plans.is_empty() { machines::dials_none() } else { machines::dials() });
    // What this machine's own relay is, before the cards that say each
    // machine's.
    for line in intro {
        text(s, fonts, Face::Ui, small, left, y, LINE, ui.label, line);
        y += LINE;
    }
    let lead = fonts.fit_shown(Face::UiMedium, small, lead, width);
    text(s, fonts, Face::UiMedium, small, left, y, LINE, ui.label, lead);
    y += LINE + 8.0;
    for (row, height) in plans.chunks(columns).zip(&rows) {
        if y + height > area.y && y < area.bottom() {
            for (i, p) in row.iter().enumerate() {
                let ink = Ink { s: &mut *s, w, look, fonts: &mut *fonts };
                card(ink, p, Rect::new(left + i as f32 * (card_w + GAP), y, card_w, p.height));
            }
        }
        y += height + GAP;
    }
    s.items.push(Item::Clip(None));
    // What is scrolled out of view can't be clicked.
    for hit in &mut s.hits[hits_from..] {
        let top = hit.rect.y.max(area.y);
        let bottom = hit.rect.bottom().min(area.bottom());
        hit.rect.h = (bottom - top).max(0.0);
        hit.rect.y = top;
    }
}

/// The cards' rows, `columns` cards each: every card made as tall as the
/// tallest in its row, as the board's grid stretches them; each row's
/// height.
fn rows_of(plans: &mut [Plan], columns: usize) -> Vec<f32> {
    plans
        .chunks_mut(columns)
        .map(|row| {
            let height = row.iter().map(|p| p.height).fold(0.0, f32::max);
            for p in row.iter_mut() {
                p.height = height;
            }
            height
        })
        .collect()
}

/// The offset from `scroll` that brings a card whose question just opened
/// wholly into a view `view` tall (its row's top, if it's taller), its
/// row's top measured from `cards_top`.
fn revealed(w: &Workspace, plans: &[Plan], columns: usize, (cards_top, scroll, view): (f32, f32, f32)) -> f32 {
    let Some(reveal) = &w.machine_settings.reveal else { return scroll };
    let mut top = cards_top;
    for row in plans.chunks(columns) {
        let height = row[0].height;
        if row.iter().any(|p| &p.m.id == reveal) {
            let scroll = scroll.max(top + height - view);
            return scroll.min(top);
        }
        top += height + GAP;
    }
    scroll
}
