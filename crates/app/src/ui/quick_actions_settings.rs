//! Settings → Quick actions section: primary `+ New group` / `+ New action`
//! controls, segmented surface switcher (including Top bar beside `⌘K`), live
//! preview strip, placed & library lists, and dedicated Group / Action editors.

mod drag_drop;
mod form;
mod group_form;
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
use crate::model::quick_actions::{ActionKind, Glyph, GroupAddTab, InPane, Placed, Surface, Tint};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;

const GAP: f32 = 12.0;
const BESIDE_LEAST: f32 = 340.0;
const BUTTON: f32 = 32.0;
const SMALL_BTN: f32 = 26.0;
const CARD_RADIUS: f32 = 14.0;
const ROW_RADIUS: f32 = 10.0;
const PAD: f32 = 14.0;

/// Button emphasis level in Settings → Quick actions.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Primary,
    AccentSoft,
    Subtle,
    Ghost,
    Danger,
}

/// One segment inside a segmented bar.
pub(super) struct SegItem {
    pub label: String,
    pub tip: String,
    pub hit: Hit,
    pub active: bool,
}

/// Parameters for a labelled button.
pub(super) struct Btn<'a> {
    pub label: &'a str,
    pub tip: &'a str,
    pub hit: Hit,
    pub tone: Tone,
}

/// Parameters for a compact square icon button.
pub(super) struct IconBtn<'a> {
    pub glyph: &'a str,
    pub tip: &'a str,
    pub hit: Hit,
    pub danger: bool,
}

/// Click targets inside Settings → Quick actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// Switch active surface tab.
    Surface(Surface),
    /// Reset active surface to defaults.
    Reset,
    /// Open a new single quick action draft.
    New,
    /// Open a new quick action group draft.
    NewGroup,
    /// Edit an existing user action by handle.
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
    /// Select the draft's target identifier directly.
    Target(String),
    /// Switch the Group editor's inline "Add directly" picker tab.
    GroupAddTab(GroupAddTab),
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
    /// Pick a bundled snippet/group glyph.
    Glyph(Glyph),
    /// Pick a user icon file from `icons/actions/`.
    CustomIcon(String),
    /// Pick a snippet/group tint swatch.
    Tint(Tint),
    /// Open the native chooser to add a custom SVG/PNG icon.
    AddIconFile,
    /// Save the active draft.
    Save,
    /// Cancel/close the active draft.
    Cancel,
    /// Ask to delete an action from `actions.toml`.
    Delete(String),
    /// Unpack a group back into standalone actions on the current surface.
    Ungroup(String),
}

/// Draw Settings → Quick actions in `column`; returns bottom y.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let mut y = draw_top_actions(c, w, column) + 10.0;
    y = draw_surface_bar(c, w, Rect { y, ..column }) + GAP;
    y = preview::draw(c, w, Rect { y, ..column }) + GAP;
    let Some(draft) = &w.quick_actions.draft else {
        return lists::draw(c, w, Rect { y, ..column });
    };
    if column.w >= 2.0 * BESIDE_LEAST + GAP {
        let left_w = ((column.w - GAP) * 0.47).round();
        let right_w = column.w - GAP - left_w;
        let left = lists::draw(c, w, Rect { y, w: left_w, ..column });
        let right = form::draw(c, w, draft, Rect { x: column.x + left_w + GAP, y, w: right_w, ..column });
        return left.max(right);
    }
    let y = form::draw(c, w, draft, Rect { y, ..column }) + GAP;
    lists::draw(c, w, Rect { y, ..column })
}

fn draw_top_actions(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let group_label = "+ New group";
    let action_label = "+ New action";
    let reset_label = format!("Reset {}", w.quick_actions.surface.label());
    let gw = button_width(c, group_label);
    let aw = button_width(c, action_label);
    let rw = button_width(c, &reset_label);
    let y = column.y;
    draw_button(c, Rect::new(column.x, y, gw, BUTTON), group_label, Hit::NewGroup, Tone::AccentSoft);
    draw_button(c, Rect::new(column.x + gw + 8.0, y, aw, BUTTON), action_label, Hit::New, Tone::Primary);
    let rx = (column.right() - rw).max(column.x + gw + aw + 16.0);
    if rx + rw <= column.right() + 1.0 {
        draw_button(c, Rect::new(rx, y, rw, BUTTON), &reset_label, Hit::Reset, Tone::Ghost);
        return y + BUTTON;
    }
    draw_button(c, Rect::new(column.x, y + BUTTON + 6.0, rw, SMALL_BTN), &reset_label, Hit::Reset, Tone::Ghost);
    y + BUTTON + 6.0 + SMALL_BTN
}

fn draw_surface_bar(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let active = w.quick_actions.surface;
    let items: Vec<SegItem> = Surface::UI_ORDER
        .into_iter()
        .map(|s| SegItem {
            label: s.label().into(),
            tip: format!("Surface: {}", s.label()),
            hit: Hit::Surface(s),
            active: active == s,
        })
        .collect();
    draw_segmented_bar(c, column, &items)
}

pub(super) fn draw_segmented_bar(c: &mut Canvas, area: Rect, items: &[SegItem]) -> f32 {
    let pad = 3.0;
    let seg_h = 28.0;
    let seg_gap = 2.0;
    let start = c.s.items.len();
    let ui = c.ui();
    c.s.boxed(Rect::new(area.x, area.y, area.w, seg_h + 2.0 * pad), ui.field, ui.border, 1.0, 10.0);
    let (mut cx, mut cy) = (area.x + pad, area.y + pad);
    let max_x = area.right() - pad;
    for item in items {
        let sw = seg_width(c, &item.label).min((area.w - 2.0 * pad).max(40.0));
        if cx > area.x + pad && cx + sw > max_x {
            cx = area.x + pad;
            cy += seg_h + seg_gap;
        }
        draw_segment(c, Rect::new(cx, cy, sw, seg_h), item);
        cx += sw + seg_gap;
    }
    let bottom = cy + seg_h + pad;
    if let Some(crate::ui::scene::Item::Rect { rect, .. }) = c.s.items.get_mut(start) {
        rect.h = bottom - area.y;
    }
    bottom
}

fn draw_segment(c: &mut Canvas, at: Rect, item: &SegItem) {
    let target = Target::QuickActionsSettings(item.hit.clone());
    let hovered = c.look.hover.as_ref() == Some(&target);
    let ui = c.ui();
    let (fill, text_colour, face) = if item.active {
        (over(ui.text.with_alpha(0.13), ui.pane), ui.text, Face::UiSemibold)
    } else if hovered {
        (over(ui.text.with_alpha(0.06), ui.pane), ui.text, Face::UiMedium)
    } else {
        (Rgba::default(), ui.secondary, Face::UiMedium)
    };
    if fill.a > 0 {
        c.s.rect(at, fill, 7.0);
    }
    let set = Type { face, size: c.look.ui_size * 12.0 / 13.0, colour: text_colour };
    let tw = c.measure(set, &item.label);
    c.text(Rect { x: at.x + ((at.w - tw) / 2.0).max(4.0), ..at }, set, shown_text(c, &item.label));
    c.s.hit_area(at, target, shown_text(c, &item.tip));
}

pub(super) fn seg_width(c: &mut Canvas, label: &str) -> f32 {
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().text };
    c.measure(set, label) + 20.0
}

pub(super) fn button_width(c: &mut Canvas, label: &str) -> f32 {
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.5 / 13.0, colour: c.ui().text };
    c.measure(set, label) + 24.0
}

pub(super) fn draw_button(c: &mut Canvas, at: Rect, label: &str, hit: Hit, tone: Tone) {
    draw_button_with_tip(c, at, Btn { label, tip: label, hit, tone });
}

pub(super) fn draw_button_with_tip(c: &mut Canvas, at: Rect, btn: Btn<'_>) {
    let target = Target::QuickActionsSettings(btn.hit);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let (fill, border, text_colour) = button_palette(c, btn.tone, hovered);
    c.s.boxed(at, fill, border, if border.a > 0 { 1.0 } else { 0.0 }, 9.0);
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.5 / 13.0, colour: text_colour };
    let tw = c.measure(set, btn.label);
    c.text(Rect { x: at.x + ((at.w - tw) / 2.0).max(4.0), ..at }, set, shown_text(c, btn.label));
    c.s.hit_area(at, target, shown_text(c, btn.tip));
}

fn button_palette(c: &Canvas, tone: Tone, hovered: bool) -> (Rgba, Rgba, Rgba) {
    let ui = c.ui();
    let none = Rgba::default();
    match tone {
        Tone::Primary => (ui.accent, none, ui.text_on_accent),
        Tone::AccentSoft => {
            let alpha = if hovered { 0.24 } else { 0.16 };
            (over(ui.accent.with_alpha(alpha), ui.pane), ui.accent.with_alpha(0.45), ui.text)
        }
        Tone::Subtle => {
            let alpha = if hovered { 0.11 } else { 0.06 };
            (over(ui.text.with_alpha(alpha), ui.pane), ui.border, ui.text)
        }
        Tone::Ghost => {
            let fill = if hovered { over(ui.text.with_alpha(0.06), ui.pane) } else { none };
            (fill, none, if hovered { ui.text } else { ui.muted })
        }
        Tone::Danger => {
            let alpha = if hovered { 0.22 } else { 0.13 };
            (over(ui.needs_you_text.with_alpha(alpha), ui.pane), ui.needs_you_text.with_alpha(0.35), ui.needs_you_text)
        }
    }
}

pub(super) fn pill_width(c: &mut Canvas, label: &str) -> f32 {
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().text };
    c.measure(set, label) + 18.0
}

pub(super) fn draw_icon_btn(c: &mut Canvas, at: Rect, btn: IconBtn<'_>) {
    let target = Target::QuickActionsSettings(btn.hit);
    let hovered = c.look.hover.as_ref() == Some(&target);
    let ui = c.ui();
    let (fill, colour) = if hovered && btn.danger {
        (over(ui.needs_you_text.with_alpha(0.16), ui.pane), ui.needs_you_text)
    } else if hovered {
        (over(ui.text.with_alpha(0.1), ui.pane), ui.text)
    } else {
        (Rgba::default(), ui.muted)
    };
    if fill.a > 0 {
        c.s.rect(at, fill, 7.0);
    }
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour };
    let tw = c.measure(set, btn.glyph);
    c.text(Rect { x: at.x + (at.w - tw) / 2.0, ..at }, set, shown_text(c, btn.glyph));
    c.s.hit_area(at, target, shown_text(c, btn.tip));
}

pub(super) fn draw_section_label(c: &mut Canvas, text: &str, x: f32, y: f32, w: f32) -> f32 {
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().secondary };
    c.text(Rect::new(x, y, w, 16.0), set, shown_text(c, text));
    y + 20.0
}

pub(super) fn draw_grip(c: &mut Canvas, x: f32, mid_y: f32) {
    let colour = c.ui().muted.with_alpha(0.45);
    for dx in [0.0, 4.0] {
        for dy in [-4.5, 0.0, 4.5] {
            c.s.dot(x + dx, mid_y + dy, 1.8, colour);
        }
    }
}

pub(super) fn shown_text(c: &Canvas, text: impl Into<String>) -> Shown {
    c.look.show(Said::AsSent(text.into()))
}

pub(super) fn fitted_text(c: &mut Canvas, row: Rect, set: Type, text: &str) -> f32 {
    let words = shown_text(c, text);
    c.fitted_shown(row, set, words)
}
