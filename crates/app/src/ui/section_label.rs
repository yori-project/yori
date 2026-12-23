//! A sidebar section's label ("SHARED WITH YOU", "AGENTS"): small
//! spaced capitals in the label colour.

use super::row_look;
use super::scene::{Item, Look, Scene, Target, baseline};
use super::sidebar::text_size;
use super::text::{Face, Fonts};
use crate::language::Said;
use crate::language::messages::sidebar;
use crate::model::layout::Rect;
use crate::model::sidebar::{self as rows, Section};

/// The space after each letter of a section's label.
const LETTER_SPACING: f32 = 0.8;

/// What a section is called, and what a click on its label does, if
/// anything.
pub(super) struct Label {
    words: Said,
    opens: Option<Target>,
}

impl Label {
    /// The sidebar's `section`: the agents' opens the Agents view.
    pub(super) fn of(section: Section) -> Label {
        Label { words: section.label(), opens: (section == Section::Agents).then_some(Target::AgentsHeading) }
    }

    /// Over a machine's sessions.
    pub(super) fn sessions() -> Label {
        Label { words: sidebar::sessions().into(), opens: None }
    }
}

/// `label` in `row`: small spaced capitals in the label colour, 8 px from its
/// top.
pub(super) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts, label: Label, row: Rect) {
    let ui = &look.theme.ui;
    let size = (text_size(look) * 11.0 / 13.0).round();
    let b = baseline(fonts, Face::UiSemibold, size, row.y + rows::LABEL_ABOVE, 14.0);
    if let Some(target) = label.opens {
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
        text: look.show(label.words).to_uppercase(),
    });
}
