//! A sidebar section's label ("SHARED WITH YOU", "AGENTS"): small
//! spaced capitals in the label colour.

use super::row_look;
use super::scene::{Item, Look, Scene, Target, baseline};
use super::sidebar::text_size;
use super::text::{Face, Fonts};
use crate::language::Said;
use crate::language::messages::sidebar;
use crate::model::layout::Rect;
use crate::model::sidebar as rows;

/// The space after each letter of a section's label.
const LETTER_SPACING: f32 = 0.8;

/// A section's label in `row`: small spaced capitals in the label colour,
/// 8 px from its top. The agents' opens the Agents view.
pub(super) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts, section: Said, target: Option<Target>, row: Rect) {
    let ui = &look.theme.ui;
    let size = (text_size(look) * 11.0 / 13.0).round();
    let b = baseline(fonts, Face::UiSemibold, size, row.y + rows::LABEL_ABOVE, 14.0);
    if let Some(target) = target {
        if look.hover.as_ref() == Some(&target) {
            s.rect(row, ui.selected.with_alpha(0.6), row_look::RADIUS);
        }
        s.hit_area(row, target, look.show(sidebar::open_agents_view()));
    }
    s.items.push(Item::Text {
        x: row.x + row_look::INSET,
        baseline: b,
        face: Face::UiSemibold,
        size,
        spacing: LETTER_SPACING,
        colour: ui.label,
        text: look.show(section).to_uppercase(),
    });
}
