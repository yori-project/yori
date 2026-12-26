//! Settings → Quick actions section: surface segmented switcher, live preview
//! strip, placed rows with reorder/remove, "Not on this surface" add list, and
//! inline action editor with snippet-only icon & tint picker.

mod form;
mod icons;
mod input;
mod lists;
mod preview;
#[cfg(test)]
mod tests;

use super::canvas::{Canvas, Type};
use super::scene::{Target, over};
use super::text::Face;
use crate::language::{Said, Shown};
use crate::model::layout::Rect;
use crate::model::quick_actions::{ActionKind, Glyph, InPane, Placed, Surface, Tint};
use crate::model::workspace::Workspace;

const GAP: f32 = 8.0;
const BESIDE_LEAST: f32 = 320.0;
const BUTTON: f32 = 26.0;
const CARD_RADIUS: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const PAD: f32 = 10.0;

/// Click targets inside Settings → Quick actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// Switch active surface tab.
    Surface(Surface),
    /// Reset active surface to defaults.
    Reset,
    /// Open a new quick action draft.
    New,
    /// Edit an existing user action by handle (from "Not on this surface").
    Edit(String),
    /// A placed row body: click edits a user action; drag reorders it (M9).
    Row(Placed),
    /// Move placed item up one slot.
    MoveUp(Placed),
    /// Move placed item down one slot.
    MoveDown(Placed),
    /// Unplace item from the active surface.
    Remove(Placed),
    /// Place an unplaced item onto the active surface.
    Add(Placed),
    /// Focus the draft's label input.
    LabelField,
    /// Select the draft's action kind.
    Kind(ActionKind),
    /// Select the draft's target identifier.
    Target(String),
    /// Add a sub-action to a group draft.
    GroupAddItem(Placed),
    /// Remove a sub-action from a group draft by index.
    GroupRemoveItem(usize),
    /// Move a sub-action inside a group draft from index to index.
    GroupMoveItem(usize, usize),
    /// Select the draft's pane execution mode.
    InPane(InPane),
    /// Toggle a surface checkbox in the draft.
    SurfaceToggle(Surface),
    /// Toggle a machine filter checkbox in the draft.
    MachineToggle(String),
    /// Pick a bundled snippet glyph.
    Glyph(Glyph),
    /// Pick a user icon file from `icons/actions/`.
    CustomIcon(String),
    /// Pick a snippet tint swatch.
    Tint(Tint),
    /// Open the native chooser to add a custom SVG/PNG icon.
    AddIconFile,
    /// Save the active draft.
    Save,
    /// Cancel/close the active draft.
    Cancel,
    /// Ask to delete an action from `actions.toml`.
    Delete(String),
}

/// Draw Settings → Quick actions in `column`; returns bottom y.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let mut y = draw_surface_bar(c, w, column) + GAP;
    y = preview::draw(c, w, Rect { y, ..column }) + GAP;
    let Some(draft) = &w.quick_actions.draft else {
        return lists::draw(c, w, Rect { y, ..column });
    };
    if column.w >= 2.0 * BESIDE_LEAST + GAP {
        let half = (column.w - GAP) / 2.0;
        let left = lists::draw(c, w, Rect { y, w: half, ..column });
        let right = form::draw(c, w, draft, Rect { x: column.x + half + GAP, y, w: half, ..column });
        return left.max(right);
    }
    let y = form::draw(c, w, draft, Rect { y, ..column }) + GAP;
    lists::draw(c, w, Rect { y, ..column })
}

fn draw_surface_bar(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let (mut x, mut y) = (column.x, column.y);
    let active = w.quick_actions.surface;
    for surface in Surface::UI_ORDER {
        let label = surface.label();
        let width = pill_width(c, label);
        if x > column.x && x + width > column.right() {
            x = column.x;
            y += BUTTON + 6.0;
        }
        let at = Rect::new(x, y, width, BUTTON);
        draw_pill(c, at, label, Hit::Surface(surface), active == surface, label);
        x += width + 6.0;
    }
    y += BUTTON + 8.0;
    let new_w = pill_width(c, "New quick action");
    draw_pill(c, Rect::new(column.x, y, new_w, BUTTON), "New quick action", Hit::New, true, "New quick action");
    let reset_w = pill_width(c, "Reset to defaults");
    draw_pill(
        c,
        Rect::new(column.x + new_w + 8.0, y, reset_w, BUTTON),
        "Reset to defaults",
        Hit::Reset,
        false,
        "Reset to defaults",
    );
    y + BUTTON
}

pub(super) fn pill_width(c: &mut Canvas, label: &str) -> f32 {
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().text };
    c.measure(set, label) + 16.0
}

pub(super) fn draw_pill(c: &mut Canvas, at: Rect, label: &str, hit: Hit, strong: bool, tip: &str) {
    let target = Target::QuickActionsSettings(hit);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let ui = c.ui();
    let (fill, text_colour) = if strong {
        (ui.accent, ui.text_on_accent)
    } else if hovered {
        (over(ui.text.with_alpha(0.11), ui.pane), ui.text)
    } else {
        (over(ui.text.with_alpha(0.06), ui.pane), ui.secondary)
    };
    c.s.rect(at, fill, at.h / 2.0);
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: text_colour };
    let tw = c.measure(set, label);
    c.text(Rect { x: at.x + (at.w - tw) / 2.0, ..at }, set, shown_text(c, label));
    c.s.hit_area(at, target, shown_text(c, tip));
}

pub(super) fn draw_section_label(c: &mut Canvas, text: &str, x: f32, y: f32, w: f32) -> f32 {
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size * 11.0 / 13.0, colour: c.ui().label };
    c.text(Rect::new(x, y, w, 15.0), set, shown_text(c, text));
    y + 17.0
}

pub(super) fn shown_text(c: &Canvas, text: impl Into<String>) -> Shown {
    c.look.show(Said::AsSent(text.into()))
}

pub(super) fn fitted_text(c: &mut Canvas, row: Rect, set: Type, text: &str) -> f32 {
    let words = shown_text(c, text);
    c.fitted_shown(row, set, words)
}
