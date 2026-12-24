//! An entry's Resume button in a history tab: bordered, as
//! "Show earlier" is, before the entry's kind tag; dimmed, with why as its
//! tooltip, while the agent can't run there.

use super::super::scene::{Look, Scene, Target, clip};
use super::super::text::{Face, Fonts};
use super::{Hit, text};
use crate::language::messages::history;
use crate::model::layout::{PaneId, Rect};
use crate::model::resume::Resume;
use crate::model::theme::Rgba;

/// The room the button takes from an entry's words, beside its kind tag,
/// at the UI's size `ui_size` (13 px: 84 px), as the button scales.
pub(super) fn room(ui_size: f32) -> f32 {
    84.0 * ui_size / 13.0
}

/// Draw `resume`'s button ending at `at`'s left, `at`'s height, as `hit`,
/// in the tab in pane `pane` whose list is `list`.
pub(super) fn button(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    (resume, hit): (&Resume, Hit),
    at: Rect,
    (pane, list): (PaneId, Rect),
) {
    let ui = &look.theme.ui;
    let size = look.ui_size * 12.0 / 13.0;
    let resume_label = look.show(history::resume());
    let w = fonts.measure(Face::UiMedium, size, resume_label.text()) + 20.0;
    let r = Rect::new(at.x - w, at.y, w, at.h);
    let target = Target::History(pane, hit);
    let hovered = look.hover.as_ref() == Some(&target) && resume.can_run();
    let fill = if hovered { ui.selected } else { Rgba::default() };
    s.boxed(r, fill, ui.dialog_border, 1.0, 7.0);
    let colour = if resume.can_run() { ui.secondary } else { ui.muted };
    // While one from its tab is starting, it says so.
    let words = if matches!(resume, Resume::Starting { .. }) { look.show(history::resuming()) } else { resume_label };
    let tw = fonts.measure(Face::UiMedium, size, words.text());
    text(s, fonts, Face::UiMedium, size, r.x + (r.w - tw) / 2.0, r.y, r.h, colour, words.clone());
    let label = match resume {
        Resume::Ready { .. } | Resume::Starting { .. } => words,
        Resume::Dimmed { why, .. } => look.show(why.clone()),
    };
    if let Some(r) = clip(r, list).filter(|c| c.h >= r.h) {
        s.hit_area(r, target, label);
    }
}
