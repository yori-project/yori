//! A pane bar's chat button (the chat closed): in the bar's action group, left of invite, the chat
//! mark and, while the session has unread messages, their count on the
//! lime pill; grey with no pill at none; pressed while the session's
//! panel is open in the window.

use super::count_pill::CountPill;
use super::icons::{self, Icon};
use crate::language::Shown;
use crate::model::chat::panel::Button;
use crate::model::layout::{PaneId, Rect};
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::text::Fonts;

/// The chat mark.
const MARK: f32 = 14.0;
/// With a count: the room before the mark, between it and the pill, and
/// after the pill.
const BEFORE: f32 = 8.0;
const BETWEEN: f32 = 6.0;
const AFTER: f32 = 4.0;

/// How wide `button` is, in a track whose round buttons are `round`
/// wide: one of them with no count.
pub(in crate::ui) fn width(fonts: &mut Fonts, look: &Look, button: &Button, round: f32) -> f32 {
    if button.unread == 0 {
        return round;
    }
    BEFORE + MARK + BETWEEN + CountPill::new(button.unread, look).width(fonts) + AFTER
}

/// Draw `pane`'s `button` at `at`, named `label` (its tooltip): as hovered
/// when pressed, its mark in the title's colour while hovered, pressed or
/// counting.
pub(in crate::ui) fn draw(
    s: &mut Scene,
    fonts: &mut Fonts,
    look: &Look,
    at: Rect,
    (pane, button, label): (PaneId, &Button, Shown),
) {
    let ui = &look.theme.ui;
    let target = Target::ChatButton(pane);
    let hovered = look.hover.as_ref() == Some(&target);
    if hovered || button.pressed {
        s.rect(at, over(ui.text.with_alpha(0.12), ui.pane), at.h / 2.0);
    }
    let lit = hovered || button.pressed || button.unread > 0;
    let colour = if lit { ui.pane_bar_title } else { ui.pane_bar_action };
    let mid = at.y + at.h / 2.0;
    let mark_x = if button.unread == 0 { at.x + (at.w - MARK) / 2.0 } else { at.x + BEFORE };
    icons::draw(s, Icon::Bubble, Rect::new(mark_x, mid - MARK / 2.0, MARK, MARK), colour);
    if button.unread > 0 {
        let pill = CountPill::new(button.unread, look);
        pill.draw(s, fonts, (mark_x + MARK + BETWEEN, mid), (ui.accent, ui.text_on_accent));
    }
    s.hit_area(at, target, label);
}
