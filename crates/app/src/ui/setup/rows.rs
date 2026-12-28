//! The setup screen's machines, or what would be written on one of them.

use crate::language::messages::setup;
use crate::language::{Said, Theirs};
use crate::model::layout::Rect;
use crate::model::setup::{ChangeLine, Changes, Hit};
use crate::model::workspace::Workspace;
use crate::model::workspace::machine_settings::setup::{RowShown, RowState};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::scene::{Target, over};
use crate::ui::text::Face;
use std::time::Instant;

/// A machine's row.
pub(super) const ROW: f32 = 52.0;
const PAD: f32 = 16.0;
const RADIUS: f32 = 14.0;
/// A row's box, tick or mark.
const MARK: f32 = 18.0;
const RETRY: f32 = 30.0;

/// The machines on a soft card of their own, from the one `from` says, as many
/// as `at` has room for. Where it ends.
pub(super) fn draw_machines(
    c: &mut Canvas,
    machines: &[RowShown],
    from: usize,
    focused: Option<usize>,
    at: Rect,
) -> f32 {
    let fits = ((at.h - 8.0) / ROW).floor().max(1.0) as usize;
    let shown = machines.len().min(fits);
    let last = machines.len() - shown;
    c.s.setup_last_line = last;
    let from = from.min(last);
    let card = Rect::new(at.x, at.y, at.w, shown as f32 * ROW + 8.0);
    c.s.rect(card, c.ui().field, RADIUS);
    for (i, machine) in machines.iter().skip(from).take(shown).enumerate() {
        let row = Rect::new(at.x, at.y + 4.0 + i as f32 * ROW, at.w, ROW);
        if focused == Some(from + i) {
            c.s.rect(row.inset(2.0, 6.0, 2.0, 6.0), c.ui().selected, 10.0);
        }
        draw_machine(c, machine, row);
    }
    if last > 0 {
        draw_scroll_bar(c, card, ScrollRange { from, shown, all: machines.len() });
    }
    card.bottom()
}

fn draw_machine(c: &mut Canvas, machine: &RowShown, row: Rect) {
    let ui = c.ui();
    let mark = Rect::new(row.x + PAD, row.y + (row.h - MARK) / 2.0, MARK, MARK);
    draw_state(c, &machine.state, mark);
    let mut right = row.right() - PAD;
    if matches!(machine.state, RowState::Failed(_)) {
        right = draw_retry(c, machine, right, row) - 10.0;
    }
    let dim = matches!(machine.state, RowState::Unavailable(_));
    let text = Rect::new(mark.right() + 12.0, row.y + 7.0, right - mark.right() - 12.0, 20.0);
    let colour = if dim { ui.label } else { ui.text };
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 14.0 / 13.0, colour };
    let name = c.look.show(machine.name.clone());
    c.fitted_shown(text, set, name);
    draw_detail(c, machine, Rect::new(text.x, text.bottom(), text.w, 18.0));
    if let RowState::Choose { .. } = machine.state {
        let name = c.look.show(setup::choose(machine.name.clone()));
        c.s.hit_area(row, Target::Setup(Hit::Tick(machine.machine.clone())), name);
    }
}

/// What is said under a machine's name; why it failed is whole in a tooltip.
fn draw_detail(c: &mut Canvas, machine: &RowShown, at: Rect) {
    let Some(detail) = &machine.detail else { return };
    let detail = c.look.show(detail.clone());
    let mut colour = c.ui().label;
    if matches!(machine.state, RowState::Failed(_)) {
        colour = c.ui().needs_you_text;
        c.s.hit_area(at, Target::Setup(Hit::Problem(machine.machine.clone())), detail.clone());
    }
    let set = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour };
    c.fitted_shown(at, set, detail);
}

fn draw_state(c: &mut Canvas, state: &RowState, at: Rect) {
    let ui = c.ui();
    let (x, y) = (at.x, at.y);
    match state {
        RowState::Choose { ticked: true } => {
            c.s.rect(at, ui.accent, 5.0);
            draw_tick(c, at, ui.text_on_accent);
        }
        RowState::Choose { ticked: false } => c.s.boxed(at, ui.dialog, ui.label, 1.5, 5.0),
        RowState::Unavailable(_) => c.s.boxed(at, ui.field, ui.button_border, 1.5, 5.0),
        RowState::Working => {
            crate::ui::sidebar::spinner(c.s, x + MARK / 2.0, y + MARK / 2.0, MARK, ui.accent, Instant::now());
        }
        RowState::Done => draw_tick(c, at, ui.running),
        RowState::Declined => c.s.line((x + 4.0, y + 9.0), (x + 14.0, y + 9.0), 2.0, ui.label),
        RowState::Failed(_) => {
            c.s.line((x + 9.0, y + 3.0), (x + 9.0, y + 10.5), 2.4, ui.needs_you_text);
            c.s.line((x + 9.0, y + 14.0), (x + 9.0, y + 14.4), 2.4, ui.needs_you_text);
        }
    }
}

fn draw_tick(c: &mut Canvas, at: Rect, colour: crate::model::theme::Rgba) {
    let (x, y) = (at.x, at.y);
    c.s.line((x + 4.5, y + 9.5), (x + 7.8, y + 12.8), 2.2, colour);
    c.s.line((x + 7.8, y + 12.8), (x + 13.7, y + 5.8), 2.2, colour);
}

/// "Retry", its right edge at `right`: its left edge.
fn draw_retry(c: &mut Canvas, machine: &RowShown, right: f32, row: Rect) -> f32 {
    let ui = c.ui();
    let target = Target::Setup(Hit::Retry(machine.machine.clone()));
    let hovered = c.look.hover.as_ref() == Some(&target);
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size, colour: ui.text };
    let label = c.look.show(setup::retry());
    let text_w = c.measure(set, label.text());
    let r = Rect::new(right - text_w - 28.0, row.y + (row.h - RETRY) / 2.0, text_w + 28.0, RETRY);
    let fill = over(ui.text.with_alpha(if hovered { 0.12 } else { 0.04 }), ui.field);
    c.s.boxed(r, fill, ui.button_border, 1.0, 10.0);
    c.text(Rect::new(r.x + 14.0, r.y, text_w, r.h), set, label);
    let name = c.look.show(setup::retry_on(machine.name.clone()));
    c.s.hit_area(r, target, name);
    r.x
}

/// A line of what would be written, and the most of them shown at once.
const LINE: f32 = 18.0;
const LINES: usize = 15;

/// What setting the machines up would write: on each, each file and all that is
/// added to it, scrolled where it is longer than there is room for. Where it
/// ends.
pub(super) fn draw_changes(c: &mut Canvas, w: &Workspace, changes: &Changes, at: Rect) -> f32 {
    let mono = Type { face: Face::Mono, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().text };
    let columns = ((at.w - 2.0 * PAD) / c.measure(mono, "0")) as usize;
    let lines = changes.lines(columns.saturating_sub("+ ".len()));
    let room = ((at.h - 2.0 * PAD) / LINE).floor().max(1.0) as usize;
    let shown = lines.len().min(LINES).min(room);
    let last = lines.len() - shown;
    c.s.setup_last_line = last;
    let from = changes.from.min(last);
    let card = Rect::new(at.x, at.y, at.w, shown as f32 * LINE + 2.0 * PAD);
    c.s.rect(card, c.ui().field, RADIUS);
    for (i, line) in lines.iter().skip(from).take(shown).enumerate() {
        draw_change(c, w, line, Rect::new(card.x + PAD, card.y + PAD + i as f32 * LINE, card.w - 2.0 * PAD, LINE));
    }
    if last > 0 {
        draw_scroll_bar(c, card, ScrollRange { from, shown, all: lines.len() });
    }
    card.bottom()
}

fn draw_change(c: &mut Canvas, w: &Workspace, line: &ChangeLine, at: Rect) {
    let ui = c.ui();
    let plain = |face, colour| Type { face, size: c.look.ui_size, colour };
    let mono = |colour| Type { face: Face::Mono, size: c.look.ui_size * 12.0 / 13.0, colour };
    let (set, words) = match line {
        ChangeLine::Machine(machine) => {
            let Some(m) = w.machines.get(machine) else { return };
            (plain(Face::UiSemibold, ui.text), m.label())
        }
        ChangeLine::Says(words) => (plain(Face::Ui, ui.muted), words.clone()),
        ChangeLine::File(machine, file) => (mono(ui.text), Said::from(Theirs::path(w.file_from_home(machine, file)))),
        ChangeLine::Adds(line) => (mono(ui.running), Said::AsSent(format!("+ {line}"))),
        ChangeLine::Continues(line) => (mono(ui.running), Said::AsSent(format!("  {line}"))),
    };
    let words = c.look.show(words);
    c.fitted_shown(at, set, words);
}

struct ScrollRange {
    from: usize,
    shown: usize,
    all: usize,
}

/// A thin bar at the card's right edge: how far it is scrolled.
fn draw_scroll_bar(c: &mut Canvas, card: Rect, range: ScrollRange) {
    let track = Rect::new(card.right() - 8.0, card.y + PAD, 4.0, card.h - 2.0 * PAD);
    let share = |lines: usize| track.h * lines as f32 / range.all as f32;
    let bar = Rect::new(track.x, track.y + share(range.from), track.w, share(range.shown));
    let colour = c.ui().label.with_alpha(0.6);
    c.s.rect(bar, colour, 2.0);
}
