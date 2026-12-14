//! The ← before the card's title on every step of adding a machine from
//! anywhere (the board `AddMachineAnywhere`): the list
//! again, stopping what is under way.

use super::Hit;
use super::pieces::Ink;
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Scene, Target, over};

/// The ← in `at`, on a step of adding a machine anywhere: where the
/// title goes (after it, or at `at` on any other).
pub(super) fn back_arrow(s: &mut Scene, w: &Workspace, ink: &Ink, at: Rect) -> f32 {
    if w.connect.anywhere_view().is_none() && w.connect.bootstrap.is_none() {
        return at.x;
    }
    let ui = &ink.look.theme.ui;
    let hovered = ink.hovered(&Hit::Back);
    s.rect(at, if hovered { ui.selected } else { over(ui.text.with_alpha(0.08), ui.dialog) }, at.h / 2.0);
    let (cx, cy, r) = (at.x + at.w / 2.0, at.y + at.h / 2.0, 5.0);
    let colour = if hovered { ui.text } else { ui.secondary };
    let stroke = crate::ui::files::STROKE;
    s.line((cx + r, cy), (cx - r, cy), stroke, colour);
    s.line((cx - r, cy), (cx - r + 4.0, cy - 4.0), stroke, colour);
    s.line((cx - r, cy), (cx - r + 4.0, cy + 4.0), stroke, colour);
    s.hit_area(at, Target::Connect(Hit::Back), "Back");
    at.x + at.w + 12.0
}
