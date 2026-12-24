//! A pane bar's shells button: sits on the action track beside the chat
//! button, showing the terminal `>_` icon and a count pill of running helper
//! shells.

use crate::language::messages::{shells, words};
use crate::language::{Message, Said, Theirs};
use crate::model::layout::{PaneId, Rect};
use crate::model::shells::Button;
use crate::ui::canvas::Canvas;
use crate::ui::chat::count_pill::CountPill;
use crate::ui::panebar::icons::terminal_icon;
use crate::ui::scene::{Look, Target, over};
use crate::ui::text::Fonts;

const MARK: f32 = 13.0;
const BEFORE: f32 = 8.0;
const BETWEEN: f32 = 6.0;
const AFTER: f32 = 4.0;

/// Width of the shells button on the pane bar's action track.
pub(in crate::ui) fn width(fonts: &mut Fonts, look: &Look, button: &Button, round: f32) -> f32 {
    if button.running == 0 {
        return round;
    }
    BEFORE + MARK + BETWEEN + CountPill::new(button.running as u64, look).width(fonts) + AFTER
}

/// Draws `pane`'s shells button at `at`.
pub(in crate::ui) fn draw(c: &mut Canvas, at: Rect, pane: PaneId, button: &Button) {
    let ui = c.ui();
    let target = Target::Shells(crate::model::shells::Hit::Button(pane));
    let hovered = c.look.hover.as_ref() == Some(&target);
    if hovered || button.pressed {
        c.s.rect(at, over(ui.text.with_alpha(0.12), ui.pane), at.h / 2.0);
    }
    let lit = hovered || button.pressed || button.running > 0;
    let colour = if lit { ui.pane_bar_title } else { ui.pane_bar_action };
    let mid = at.y + at.h / 2.0;
    let mark_x = if button.running == 0 { at.x + (at.w - MARK) / 2.0 } else { at.x + BEFORE };
    terminal_icon(c.s, mark_x + MARK / 2.0, mid, MARK, colour);
    if button.running > 0 {
        let pill = CountPill::new(button.running as u64, c.look);
        pill.draw(c.s, c.fonts, (mark_x + MARK + BETWEEN, mid), (ui.accent, ui.text_on_accent));
    }
    c.s.hit_area(at, target, c.look.show(tooltip_label(button)));
}

/// "Shells: 2 running · 1 exited".
fn tooltip_label(button: &Button) -> Message {
    words::because(shells::title(), counts(button.running, button.total - button.running))
}

/// How many helpers run and how many have exited, each only where there are
/// any: "2 running · 1 exited".
pub(super) fn counts(running: usize, exited: usize) -> Said {
    let (runs, ended) = (shells::count_running(Theirs::number(running)), shells::count_exited(Theirs::number(exited)));
    match (running, exited) {
        (_, 0) => runs.into(),
        (0, _) => ended.into(),
        _ => words::joined(runs, ended).into(),
    }
}
