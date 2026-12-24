//! The ← before the card's title on every step of adding a machine from
//! anywhere (the board `AddMachineAnywhere`): the list
//! again, stopping what is under way.

use super::Hit;
use super::pieces::Ink;
use crate::language::messages::connect;
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Scene, Target};

/// The ← in `at`, on a step of adding a machine anywhere: where the
/// title goes (after it, or at `at` on any other).
pub(super) fn back_arrow(s: &mut Scene, w: &Workspace, ink: &Ink, at: Rect) -> f32 {
    if w.connect.anywhere_view().is_none() && w.connect.bootstrap.is_none() {
        return at.x;
    }
    let ui = &ink.look.theme.ui;
    crate::ui::back_button::draw(s, ui, at, ui.dialog, ink.hovered(&Hit::Back));
    s.hit_area(at, Target::Connect(Hit::Back), ink.show(connect::back()));
    at.x + at.w + 12.0
}
