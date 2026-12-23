//! The round ← that goes back a step, before a title.

use super::files::STROKE;
use super::scene::{Scene, over};
use crate::model::layout::Rect;
use crate::model::theme::{Rgba, UiColours};

/// The ← filling `at`, on a surface coloured `behind`.
pub(super) fn draw(s: &mut Scene, ui: &UiColours, at: Rect, behind: Rgba, hovered: bool) {
    s.rect(at, if hovered { ui.selected } else { over(ui.text.with_alpha(0.08), behind) }, at.h / 2.0);
    let (cx, cy, r) = (at.x + at.w / 2.0, at.y + at.h / 2.0, 5.0);
    let colour = if hovered { ui.text } else { ui.secondary };
    s.line((cx + r, cy), (cx - r, cy), STROKE, colour);
    s.line((cx - r, cy), (cx - r + 4.0, cy - 4.0), STROKE, colour);
    s.line((cx - r, cy), (cx - r + 4.0, cy + 4.0), STROKE, colour);
}
