//! The Agents view, drawn in its tab's pane: its
//! title and line, the
//! choice "By urgency" / "By machine" and the "Mine only" toggle beside
//! it, then each group headed "TITLE · count" (13 px, capitals, 0.8 px
//! apart, in its state's colour) over its rows (radius 12, the dialog
//! colour on the strip's divider colour, padding 14 × 16): the state's
//! dot (10 px), the program's mark (16 px), the line (500) over where it
//! runs (13 px, muted), who (13 px), how long (mono 12 px) and one
//! bordered 32 px button. The board's page becomes a tab: no "Back to
//! workspace", the strip is the way back. What the model lists and words
//! is `model::agents_view`; what a click does, `workspace/agents_view.rs`.

use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::language::messages::{agents, panes, words};
use crate::language::{Shown, Theirs};
use crate::model::agents_view::{self as view, Button, Dropped, Heading, Order};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use yori_client::agents::State;

/// The page's padding, either side and on top (the board's page: 16 px
/// at the sides of a 1440 px window; a tab is narrower, so the settings
/// tab's 24).
const PAD: f32 = 24.0;
/// The board's `max-width: 1120px`.
const MAX_WIDTH: f32 = 1120.0;
/// A row's padding: 14 above and below, 16 at the sides.
const ROW_PAD: (f32, f32) = (14.0, 16.0);
/// Between rows of a group, and between a heading and its rows (the
/// board's `gap: 8px`).
const ROW_GAP: f32 = 8.0;
/// Between groups, and between the header and the first (the board's
/// `gap: 28px`).
const GROUP_GAP: f32 = 28.0;
/// A button's height, and the choice's (the board's 32 px).
const BUTTON_H: f32 = 32.0;

/// What the view drew, for `state` and the window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawn {
    /// What its rows left out (narrow).
    pub dropped: Dropped,
    /// How far its rows scrolled, held within what there is.
    pub scroll: f32,
    /// The furthest they may scroll.
    pub most: f32,
}

/// `text` at `x` on `baseline`, in `face` at `size`, `spacing` after each glyph.
fn text(
    s: &mut Scene,
    (x, baseline): (f32, f32),
    (face, size, spacing): (Face, f32, f32),
    colour: Rgba,
    text: impl Into<Shown>,
) {
    s.items.push(Item::Text { x, baseline, face, size, spacing, colour, text: text.into() });
}

/// The width of `t` in `face` at `size`, `spacing` added after each character.
fn width(fonts: &mut Fonts, face: Face, size: f32, spacing: f32, t: &str) -> f32 {
    fonts.measure(face, size, t) + spacing * t.chars().count() as f32
}

/// The view, in its tab's pane at `rect`.
pub(super) fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, rect: Rect, focused: bool) -> Drawn {
    let ui = &look.theme.ui;
    let k = look.ui_size / 13.0;
    let border = if focused { super::scene::over(ui.focus, ui.pane) } else { ui.border };
    s.boxed(rect, ui.pane, border, 1.0, look.theme.pane.radius);
    s.hit_area(rect, Target::AgentsPage, "");
    let width_all = (rect.w - 2.0 * PAD).clamp(0.0, MAX_WIDTH);
    let left = rect.x + ((rect.w - width_all) / 2.0).max(PAD);
    let right = left + width_all;

    // The header: the title (28 px semibold) and the line, the choices at
    // its right, or under it where they don't fit beside it.
    let title_size = (28.0 * k).round();
    let line_size = look.ui_size;
    let mut y = rect.y + PAD;
    let title_h = (title_size * 1.25).round();
    let line_h = (line_size * 1.4).round();
    let header_h = title_h + 6.0 + line_h;
    let controls = controls_width(fonts, look);
    let (title, line) = (look.show(panes::agents()), look.show(agents::line()));
    let said = width(fonts, Face::UiSemibold, title_size, 0.0, title.text());
    let said = said.max(width(fonts, Face::Ui, line_size, 0.0, line.text()));
    let beside = said + 24.0 + controls <= width_all;
    text(
        s,
        (left, baseline(fonts, Face::UiSemibold, title_size, y, title_h)),
        (Face::UiSemibold, title_size, 0.0),
        ui.text,
        title,
    );
    let room = if beside { width_all - controls - 24.0 } else { width_all };
    let line = fonts.fit_shown(Face::Ui, line_size, line, room.max(0.0));
    text(
        s,
        (left, baseline(fonts, Face::Ui, line_size, y + title_h + 6.0, line_h)),
        (Face::Ui, line_size, 0.0),
        ui.muted,
        line,
    );
    let control_h = BUTTON_H + 8.0;
    if beside {
        draw_controls(s, w, look, fonts, (right - controls, y + header_h - control_h), false);
        y += header_h;
    } else {
        // Under the line; the toggle under the choice where both don't fit.
        y += header_h + 12.0;
        let stacked = controls > width_all;
        y += draw_controls(s, w, look, fonts, (left, y), stacked);
    }
    y += GROUP_GAP;

    // The groups, scrolled under the header.
    let listing = w.agents_listing();
    let area = Rect::new(rect.x + 1.0, y, (rect.w - 2.0).max(0.0), (rect.bottom() - 1.0 - y).max(0.0));
    if let Some(empty) = listing.empty {
        let said = fonts.fit_shown(Face::Ui, line_size, look.show(empty), width_all);
        text(s, (left, baseline(fonts, Face::Ui, line_size, y, line_h)), (Face::Ui, line_size, 0.0), ui.muted, said);
        return Drawn::default();
    }
    let heading_size = look.ui_size;
    let heading_h = (heading_size * 1.4).round();
    let line_size = (14.0 * k).round();
    let where_size = look.ui_size;
    let row_h = (ROW_PAD.0 * 2.0 + line_size * 1.35 + 3.0 + where_size * 1.35).round();
    // Every row's columns line up: the widest button, who's widest words
    // (within its bounds), how long's 56 px.
    let rows: Vec<&view::Row> = listing.groups.iter().flat_map(|g| &g.rows).collect();
    let button_w = rows.iter().map(|r| button_width(fonts, look, r.button)).fold(0.0_f32, f32::max);
    let who_w = rows
        .iter()
        .map(|r| width(fonts, Face::Ui, where_size, 0.0, who(look, r).text()))
        .fold(0.0_f32, f32::max)
        .clamp(view::WHO_MIN, view::WHO_MAX);
    let inside = width_all - 2.0 * ROW_PAD.1;
    let fixed = 10.0 + view::GAP + 16.0 + 10.0 + view::GAP + button_w;
    let dropped = view::dropped(inside, fixed, who_w);
    let total: f32 = listing
        .groups
        .iter()
        .map(|g| heading_h + ROW_GAP + g.rows.len() as f32 * (row_h + ROW_GAP) - ROW_GAP)
        .sum::<f32>()
        + GROUP_GAP * (listing.groups.len().saturating_sub(1)) as f32
        + PAD;
    let most = (total - area.h).max(0.0);
    let scroll = w.agents_view.scroll.clamp(0.0, most);
    let first = s.hits.len();
    s.items.push(Item::Clip(Some(area)));
    let mut gy = y - scroll;
    for group in &listing.groups {
        let colour = match &group.heading {
            Heading::State(state) => super::sidebar::group_colour(look, *state),
            Heading::Machine(..) => ui.label,
        };
        let heading = look.show(words::joined(group.title(), Theirs::number(group.rows.len()))).to_uppercase();
        let heading = fonts.fit_shown(Face::UiMedium, heading_size, heading, width_all);
        if gy + heading_h > area.y && gy < area.bottom() {
            let b = baseline(fonts, Face::UiMedium, heading_size, gy, heading_h);
            text(s, (left, b), (Face::UiMedium, heading_size, 0.8), colour, heading);
        }
        gy += heading_h + ROW_GAP;
        for r in &group.rows {
            let row = Rect::new(left, gy, width_all, row_h);
            if row.bottom() > area.y && row.y < area.bottom() {
                draw_row(s, look, fonts, r, row, (button_w, who_w), dropped, (line_size, where_size));
            }
            gy += row_h + ROW_GAP;
        }
        gy += GROUP_GAP - ROW_GAP;
    }
    s.items.push(Item::Clip(None));
    // Nothing scrolled out of view takes a click.
    for h in &mut s.hits[first..] {
        let top = h.rect.y.max(area.y);
        let bottom = h.rect.bottom().min(area.bottom());
        h.rect = Rect::new(h.rect.x, top, h.rect.w, (bottom - top).max(0.0));
    }
    Drawn { dropped, scroll, most }
}

/// How wide the choice and the toggle are, side by side.
fn controls_width(fonts: &mut Fonts, look: &Look) -> f32 {
    let order: f32 = [Order::Urgency, Order::Machine]
        .iter()
        .map(|o| segment_width(fonts, look, &look.show(o.label()), false))
        .sum::<f32>();
    8.0 + order + 4.0 + 10.0 + 8.0 + segment_width(fonts, look, &look.show(agents::mine_only()), true)
}

/// A segment's width: its words, 12 px either side; a toggle's check besides.
fn segment_width(fonts: &mut Fonts, look: &Look, label: &Shown, check: bool) -> f32 {
    width(fonts, Face::Ui, look.ui_size, 0.0, label.text()) + 24.0 + if check { 16.0 } else { 0.0 }
}

/// "By urgency" / "By machine" (the board's segmented choice: 32 px, radius
/// 7, in a radius-10 group of the dialog colour), then "Mine only", a
/// toggle beside it in a group of its own (under it, `stacked`), a check
/// before its words while it's on. Left at `x`, top at `y`; how tall.
fn draw_controls(
    s: &mut Scene,
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    (x, y): (f32, f32),
    stacked: bool,
) -> f32 {
    let ui = &look.theme.ui;
    let size = look.ui_size;
    let h = BUTTON_H + 8.0;
    let order_w: f32 = [Order::Urgency, Order::Machine]
        .iter()
        .map(|o| segment_width(fonts, look, &look.show(o.label()), false))
        .sum::<f32>()
        + 4.0
        + 8.0;
    s.boxed(Rect::new(x, y, order_w, h), ui.dialog, ui.tab_divider, 1.0, 10.0);
    let mut bx = x + 4.0;
    for order in [Order::Urgency, Order::Machine] {
        let label = look.show(order.label());
        let bw = segment_width(fonts, look, &label, false);
        let r = Rect::new(bx, y + 4.0, bw, BUTTON_H);
        let target = Target::AgentsOrder(order);
        let on = w.agents_view.order == order;
        let hovered = look.hover.as_ref() == Some(&target);
        if on {
            s.rect(r, ui.tab_divider, 7.0);
        } else if hovered {
            s.rect(r, ui.selected, 7.0);
        }
        let colour = if on || hovered { ui.text } else { ui.muted };
        text(s, (r.x + 12.0, baseline(fonts, Face::Ui, size, r.y, r.h)), (Face::Ui, size, 0.0), colour, label.clone());
        s.hit_area(r, target, label);
        bx += bw + 4.0;
    }
    let (mx, y) = if stacked { (x, y + h + 8.0) } else { (x + order_w + 10.0, y) };
    let mine_only = look.show(agents::mine_only());
    let mine = segment_width(fonts, look, &mine_only, true);
    s.boxed(Rect::new(mx, y, mine + 8.0, h), ui.dialog, ui.tab_divider, 1.0, 10.0);
    let r = Rect::new(mx + 4.0, y + 4.0, mine, BUTTON_H);
    let on = w.agents_view.mine_only;
    let hovered = look.hover.as_ref() == Some(&Target::AgentsMine);
    if on {
        s.rect(r, ui.tab_divider, 7.0);
    } else if hovered {
        s.rect(r, ui.selected, 7.0);
    }
    let colour = if on || hovered { ui.text } else { ui.muted };
    // A box, checked while it's on.
    let (cx, cy) = (r.x + 12.0 + 5.0, r.y + r.h / 2.0);
    let st = super::files::STROKE;
    if on {
        s.line((cx - 4.0, cy), (cx - 1.0, cy + 3.0), st, ui.accent);
        s.line((cx - 1.0, cy + 3.0), (cx + 4.5, cy - 3.5), st, ui.accent);
    } else {
        s.boxed(Rect::new(cx - 4.5, cy - 4.5, 9.0, 9.0), Rgba::default(), colour, st, 2.0);
    }
    let b = baseline(fonts, Face::Ui, size, r.y, r.h);
    text(s, (r.x + 12.0 + 16.0, b), (Face::Ui, size, 0.0), colour, mine_only.clone());
    s.hit_area(r, Target::AgentsMine, mine_only);
    if stacked { 2.0 * h + 8.0 } else { h }
}

/// A button's width: its words, 12 px either side.
fn button_width(fonts: &mut Fonts, look: &Look, b: Button) -> f32 {
    width(fonts, Face::Ui, look.ui_size, 0.0, look.show(b.label()).text()) + 24.0
}

/// One row at `row`; its columns `(button, who)` wide.
#[allow(clippy::too_many_arguments)] // one row: its words, where and how wide each part is
fn draw_row(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    r: &view::Row,
    row: Rect,
    (button_w, who_w): (f32, f32),
    dropped: Dropped,
    (line_size, where_size): (f32, f32),
) {
    let ui = &look.theme.ui;
    let a = &r.agent;
    let target =
        Target::AgentsRow { machine: a.machine.clone(), session: a.session.clone(), terminal: a.terminal.clone() };
    let press =
        Target::AgentsButton { machine: a.machine.clone(), session: a.session.clone(), terminal: a.terminal.clone() };
    let hovered = look.hover.as_ref() == Some(&target);
    s.boxed(row, if hovered { ui.selected } else { ui.dialog }, ui.tab_divider, 1.0, 12.0);
    let cy = row.y + row.h / 2.0;
    let mut x = row.x + ROW_PAD.1;
    let colour = super::sidebar::group_colour(look, a.state);
    s.dot(x + 5.0, cy, 10.0, colour);
    x += 10.0 + view::GAP;
    let exited = a.state == State::Exited;
    let mark = if exited { a.mark.dulled() } else { a.mark.clone() };
    super::scene::mark(s, fonts, look, &mark, Rect::new(x, cy - 8.0, 16.0, 16.0));
    x += 16.0 + 10.0;

    // From the right: the button, how long, who.
    let mut end = row.right() - ROW_PAD.1;
    let bw = button_width(fonts, look, r.button);
    let button = Rect::new(end - bw, cy - BUTTON_H / 2.0, bw, BUTTON_H);
    let on_button = look.hover.as_ref() == Some(&press);
    s.boxed(button, if on_button { ui.selected } else { Rgba::default() }, ui.dialog_border, 1.0, 8.0);
    let size = look.ui_size;
    let at = (button.x + 12.0, baseline(fonts, Face::Ui, size, button.y, button.h));
    text(s, at, (Face::Ui, size, 0.0), ui.text, look.show(r.button.label()));
    end -= button_w + view::GAP;
    if !dropped.age {
        if let Some(age) = &r.age {
            let mono = (12.0 * look.ui_size / 13.0).round();
            let age = look.show(age.clone());
            let at =
                (end - fonts.measure(Face::Mono, mono, age.text()), baseline(fonts, Face::Mono, mono, row.y, row.h));
            text(s, at, (Face::Mono, mono, 0.0), ui.muted, age);
        }
        end -= view::AGE_W + view::GAP;
    }
    if !dropped.who {
        let who = fonts.fit_shown(Face::Ui, where_size, who(look, r), who_w);
        let b = baseline(fonts, Face::Ui, where_size, row.y, row.h);
        text(s, (end - who_w, b), (Face::Ui, where_size, 0.0), ui.secondary, who);
        end -= who_w + view::GAP;
    }
    // The line (500) over where it runs.
    let room = (end - x).max(0.0);
    let line_h = (line_size * 1.35).round();
    let top = row.y + ROW_PAD.0;
    let line = fonts.fit_shown(Face::UiMedium, line_size, look.show(Theirs::name(&a.line)), room);
    let lc = if exited { ui.muted } else { ui.text };
    text(s, (x, baseline(fonts, Face::UiMedium, line_size, top, line_h)), (Face::UiMedium, line_size, 0.0), lc, line);
    let where_h = (where_size * 1.35).round();
    let place = fonts.fit_shown(Face::Ui, where_size, look.show(a.place()), room);
    let b = baseline(fonts, Face::Ui, where_size, top + line_h + 3.0, where_h);
    text(s, (x, b), (Face::Ui, where_size, 0.0), ui.muted, place);

    let (name, on) = (Theirs::name(&a.name), Theirs::name(&a.machine_name));
    s.hit_area(row, target, look.show(agents::go_to(name.clone(), on.clone(), Theirs::name(&a.line))));
    s.hit_area(button, press, look.show(agents::button_for(r.button.label(), name, on)));
}

/// Who a row says, nothing where nobody is known.
fn who(look: &Look, r: &view::Row) -> Shown {
    r.who.as_ref().map_or_else(|| Shown::from(""), |who| look.show(who.clone()))
}
