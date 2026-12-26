//! Action editor form in Settings → Quick actions (plus shared Label, Show on,
//! Machines, and Footer helpers reused by `group_form`).

use super::group_form;
use super::icons::draw_icon_section;
use super::{
    BUTTON, Btn, CARD_RADIUS, Hit, PAD, SegItem, Tone, button_width, draw_button_with_tip, draw_section_label,
    draw_segmented_bar, fitted_text, pill_width, shown_text,
};
use crate::language::messages::snippets as snippet_msgs;
use crate::model::layout::Rect;
use crate::model::quick_actions::{ActionKind, InPane, QuickActionDraft, Surface};
use crate::model::workspace::{DropdownRow, Workspace};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::form::controls::{self, CONTROL, Dropdown, Place, Shows};
use crate::ui::scene::{Target, over};
use crate::ui::text::Face;

/// Caption and placeholder text for a single-line input field.
pub(super) struct FieldCopy<'a> {
    pub caption: &'a str,
    pub placeholder: &'a str,
}

struct CheckTile<'a> {
    label: &'a str,
    tip: &'a str,
    hit: Hit,
    ticked: bool,
    disabled: bool,
}

/// Draw the quick action (or group) editor card in `column`; returns bottom y.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, column: Rect) -> f32 {
    if draft.is_group() {
        return group_form::draw(c, w, draft, column);
    }
    let ui = c.ui();
    let start = c.s.items.len();
    c.s.boxed(
        Rect::new(column.x, column.y, column.w, 10.0),
        over(ui.text.with_alpha(0.035), ui.pane),
        ui.border,
        1.0,
        CARD_RADIUS,
    );
    let inner = Rect::new(column.x + PAD, column.y + PAD, column.w - 2.0 * PAD, 0.0);
    let heading = if draft.editing.is_some() { "Edit quick action" } else { "New quick action" };
    let mut y = draw_action_heading(c, heading, inner.x, inner.y, inner.w) + 10.0;
    let copy = FieldCopy { caption: "Label", placeholder: "e.g. Run tests" };
    y = draw_label_field(c, w, draft, copy, Rect::new(inner.x, y, inner.w, 0.0)) + 12.0;
    y = draw_kind_row(c, draft, inner.x, y, inner.w) + 12.0;
    y = draw_target_section(c, w, draft, Rect::new(inner.x, y, inner.w, 0.0)) + 12.0;
    y = draw_in_pane_section(c, draft, inner.x, y, inner.w);
    y = draw_icon_section(c, w, draft, Rect::new(inner.x, y, inner.w, 0.0)) + 12.0;
    y = draw_surfaces_section(c, draft, inner.x, y, inner.w) + 12.0;
    y = draw_machines_section(c, w, draft, Rect::new(inner.x, y, inner.w, 0.0)) + 10.0;
    y = draw_form_error(c, draft, inner.x, y, inner.w);
    y = draw_form_footer(c, draft, "Save", Rect::new(inner.x, y, inner.w, 0.0)) + PAD;
    if let Some(crate::ui::scene::Item::Rect { rect, .. }) = c.s.items.get_mut(start) {
        rect.h = y - column.y;
    }
    y
}

fn draw_action_heading(c: &mut Canvas, heading: &str, x: f32, y: f32, width: f32) -> f32 {
    let title = Type { face: Face::UiSemibold, size: c.look.ui_size * 15.0 / 13.0, colour: c.ui().text };
    c.text(Rect::new(x, y, width, 22.0), title, shown_text(c, heading));
    y + 24.0
}

pub(super) fn draw_label_field(
    c: &mut Canvas,
    w: &Workspace,
    draft: &QuickActionDraft,
    copy: FieldCopy<'_>,
    area: Rect,
) -> f32 {
    let y = draw_section_label(c, copy.caption, area.x, area.y, area.w);
    let box_r = Rect::new(area.x, y, area.w, 34.0);
    let ui = c.ui();
    let focused = w.quick_action_form_shown();
    let border = if focused { ui.focus } else { ui.border };
    c.s.boxed(box_r, ui.field, border, 1.0, 9.0);
    let text = draft.label.editor.text();
    let set = Type {
        face: Face::Ui,
        size: c.look.ui_size,
        colour: if text.is_empty() && !focused { ui.muted } else { ui.text },
    };
    let text_area = Rect::new(box_r.x + 11.0, box_r.y, (box_r.w - 22.0).max(0.0), box_r.h);
    let col =
        draft.label.editor.carets_visual().into_iter().find(|(_, _, p)| *p).map_or(text.chars().count(), |(_, c, _)| c);
    let view_start = if focused { label_view_start(c, set, &text, col, text_area.w) } else { 0 };
    let view = LabelView { set, area: text_area, text: &text, col, start: view_start };
    draw_label_selection(c, draft, &view);
    let visible: String =
        if text.is_empty() && !focused { copy.placeholder.into() } else { text.chars().skip(view_start).collect() };
    fitted_text(c, text_area, set, &visible);
    if focused {
        draw_label_caret_and_ime(c, draft, &view);
    }
    c.s.hit_area(box_r, Target::QuickActionsSettings(Hit::LabelField), shown_text(c, copy.caption));
    box_r.bottom()
}

struct LabelView<'a> {
    set: Type,
    area: Rect,
    text: &'a str,
    col: usize,
    start: usize,
}

fn label_view_start(c: &mut Canvas, set: Type, text: &str, col: usize, room: f32) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let caret = col.min(chars.len());
    let mut start = 0usize;
    while start < caret {
        let slice: String = chars[start..caret].iter().collect();
        if c.measure(set, &slice) <= (room - 4.0).max(0.0) {
            break;
        }
        start += 1;
    }
    start
}

fn draw_label_selection(c: &mut Canvas, draft: &QuickActionDraft, view: &LabelView<'_>) {
    let visible: Vec<char> = view.text.chars().skip(view.start).collect();
    for (from, to) in draft.label.editor.selection_spans_on_line(0) {
        if to <= view.start {
            continue;
        }
        let lo = from.saturating_sub(view.start).min(visible.len());
        let hi = to.saturating_sub(view.start).min(visible.len());
        let before: String = visible[..lo].iter().collect();
        let selected: String = visible[lo..hi].iter().collect();
        let sx = view.area.x + c.measure(view.set, &before).min(view.area.w);
        let sw = c.measure(view.set, &selected).min((view.area.x + view.area.w - sx).max(0.0));
        if sw > 0.0 {
            c.s.rect(Rect::new(sx, view.area.y + 7.0, sw, 20.0), c.look.theme.look.selection, 3.0);
        }
    }
}

fn draw_label_caret_and_ime(c: &mut Canvas, draft: &QuickActionDraft, view: &LabelView<'_>) {
    let prefix: String = view.text.chars().skip(view.start).take(view.col.saturating_sub(view.start)).collect();
    let caret_x = view.area.x + c.measure(view.set, &prefix).min(view.area.w);
    let caret_r = Rect::new(caret_x, view.area.y + 7.0, 1.5, 20.0);
    c.s.cursor = Some(caret_r);
    if let Some(marked) = &draft.label.editor.marked {
        let mw = c.measure(view.set, marked).min((view.area.x + view.area.w - caret_x).max(0.0));
        let box_m = Rect::new(caret_x, view.area.y + 5.0, mw, 24.0);
        c.s.rect(box_m, c.ui().field, 0.0);
        fitted_text(c, box_m, view.set, marked);
        c.s.rect(Rect::new(caret_x, box_m.bottom() - 1.5, mw, 1.5), c.ui().accent, 0.0);
    } else if c.look.focused && c.look.blink_on {
        c.s.rect(caret_r, c.ui().accent, 0.0);
    }
}

fn draw_kind_row(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let y = draw_section_label(c, "Type", x, y, width);
    let choices: Vec<SegItem> = ActionKind::SINGLE_ALL
        .into_iter()
        .map(|k| SegItem {
            label: k.label().into(),
            tip: format!("Kind: {}", k.label()),
            hit: Hit::Kind(k),
            active: draft.kind == k,
        })
        .collect();
    draw_segmented_bar(c, Rect::new(x, y, width, 0.0), &choices)
}

fn target_caption(kind: ActionKind) -> &'static str {
    match kind {
        ActionKind::Snippet => "Snippet",
        ActionKind::Agent => "Agent",
        ActionKind::Panel => "Panel",
        ActionKind::Extension => "Extension",
        ActionKind::Builtin => "Built-in",
        ActionKind::Group => "Target",
    }
}

fn empty_target_message(kind: ActionKind) -> &'static str {
    match kind {
        ActionKind::Snippet => "No snippets saved yet. Create one in Settings → Snippets first.",
        ActionKind::Extension => "No extensions installed yet.",
        _ => "No targets available.",
    }
}

fn draw_target_section(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, area: Rect) -> f32 {
    let (x, y, width) = (area.x, area.y, area.w);
    let caption = target_caption(draft.kind);
    if w.quick_action_target_options(draft.kind).is_empty() {
        let y = draw_section_label(c, caption, x, y, width);
        let set = Type { face: Face::Ui, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().muted };
        fitted_text(c, Rect::new(x, y, width, 22.0), set, empty_target_message(draft.kind));
        return y + 24.0;
    }
    let row_of = DropdownRow::QuickActionTarget;
    let words = w.dropdown_shows(row_of);
    let open = w.win().dropdown.as_ref().is_some_and(|list| list.row == row_of);
    let dd_w = controls::field_extent().w;
    let beside = width >= dd_w + 90.0;
    let dd_y = if beside {
        let label_t = Type { face: Face::UiSemibold, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().secondary };
        c.text(Rect::new(x, y, (width - dd_w - 8.0).max(0.0), CONTROL), label_t, shown_text(c, caption));
        y
    } else {
        draw_section_label(c, caption, x, y, width)
    };
    let right = if beside { x + width } else { (x + dd_w).min(x + width) };
    let place = Place { right, y: dd_y, key: row_of.key(), name: snippet_msgs::target().into(), under: false };
    controls::dropdown(c.s, c.look, c.fonts, place, Dropdown { row: row_of, shows: Shows { words: &words, open } });
    dd_y + CONTROL
}

fn draw_in_pane_section(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let modes: &[InPane] = match draft.kind {
        ActionKind::Snippet => &InPane::FOR_SNIPPET,
        ActionKind::Agent => &InPane::FOR_AGENT,
        _ => return y,
    };
    let y = draw_section_label(c, "When clicked on a bar", x, y, width);
    let choices: Vec<SegItem> = modes
        .iter()
        .copied()
        .map(|m| SegItem {
            label: m.label().into(),
            tip: format!("In pane: {}", m.label()),
            hit: Hit::InPane(m),
            active: draft.in_pane == m,
        })
        .collect();
    draw_segmented_bar(c, Rect::new(x, y, width, 0.0), &choices) + 12.0
}

pub(super) fn draw_surfaces_section(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let y = draw_section_label(c, "Show on", x, y, width);
    let cols = if width >= 285.0 { 3 } else { 2 };
    let gap = 6.0;
    let tile_w = ((width - gap * (cols - 1) as f32) / cols as f32).floor();
    let tile_h = 30.0;
    for (i, s) in Surface::UI_ORDER.into_iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let at = Rect::new(x + col as f32 * (tile_w + gap), y + row as f32 * (tile_h + gap), tile_w, tile_h);
        let ticked = draft.surfaces.contains(&s);
        let compat = draft.compatible_surface(s);
        let tip = match compat {
            Ok(()) => format!("Show on: {}", s.label()),
            Err(why) => format!("Show on: {}: {why}", s.label()),
        };
        let tile =
            CheckTile { label: s.label(), tip: &tip, hit: Hit::SurfaceToggle(s), ticked, disabled: compat.is_err() };
        draw_check_tile(c, at, tile);
    }
    let rows = Surface::UI_ORDER.len().div_ceil(cols);
    y + rows as f32 * tile_h + rows.saturating_sub(1) as f32 * gap
}

fn draw_check_tile(c: &mut Canvas, at: Rect, tile: CheckTile<'_>) {
    let ui = c.ui();
    let target = Target::QuickActionsSettings(tile.hit);
    let hovered = !tile.disabled && c.look.hover.as_ref() == Some(&target);
    let (fill, border, text_c) = if tile.disabled {
        (over(ui.text.with_alpha(0.02), ui.pane), ui.border.with_alpha(0.5), ui.muted)
    } else if tile.ticked {
        (over(ui.accent.with_alpha(0.14), ui.pane), ui.accent.with_alpha(0.45), ui.text)
    } else if hovered {
        (over(ui.text.with_alpha(0.07), ui.pane), ui.border, ui.text)
    } else {
        (ui.field, ui.border, ui.secondary)
    };
    c.s.boxed(at, fill, border, 1.0, 8.0);
    let cb = Rect::new(at.x + 8.0, at.y + (at.h - 14.0) / 2.0, 14.0, 14.0);
    if tile.ticked {
        c.s.rect(cb, ui.accent, 4.0);
        let check = Type { face: Face::UiSemibold, size: c.look.ui_size * 10.0 / 13.0, colour: ui.text_on_accent };
        c.text(Rect::new(cb.x + 3.0, cb.y, cb.w - 3.0, cb.h), check, shown_text(c, "✓"));
    } else {
        c.s.boxed(cb, crate::model::theme::Rgba::default(), ui.muted.with_alpha(0.6), 1.2, 4.0);
    }
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 11.5 / 13.0, colour: text_c };
    fitted_text(
        c,
        Rect::new(cb.right() + 7.0, at.y, (at.right() - 6.0 - cb.right() - 7.0).max(0.0), at.h),
        set,
        tile.label,
    );
    c.s.hit_area(at, target, shown_text(c, tile.tip));
}

pub(super) fn draw_machines_section(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, area: Rect) -> f32 {
    let (x, y, width) = (area.x, area.y, area.w);
    let caption = if draft.machines.is_empty() { "Machines (every machine)" } else { "Machines (only selected)" };
    let y = draw_section_label(c, caption, x, y, width);
    let mut names: Vec<String> = w.machines.owned().chain(w.machines.shared()).map(|m| m.name.clone()).collect();
    for extra in &draft.machines {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(extra)) {
            names.push(extra.clone());
        }
    }
    let (mut cx, mut cy) = (x, y);
    let tile_h = 28.0;
    for name in names {
        let active = draft.machines.iter().any(|m| m.eq_ignore_ascii_case(&name));
        let tw = (pill_width(c, &name) + 18.0).min(width);
        if cx > x && cx + tw > x + width {
            cx = x;
            cy += tile_h + 6.0;
        }
        let tip = format!("Only on: {name}");
        let tile = CheckTile {
            label: &name,
            tip: &tip,
            hit: Hit::MachineToggle(name.clone()),
            ticked: active,
            disabled: false,
        };
        draw_check_tile(c, Rect::new(cx, cy, tw, tile_h), tile);
        cx += tw + 6.0;
    }
    cy + tile_h
}

pub(super) fn draw_form_error(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let Some(err) = &draft.error else { return y };
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().needs_you_text };
    fitted_text(c, Rect::new(x, y, width, 20.0), set, err);
    y + 24.0
}

pub(super) fn draw_form_footer(c: &mut Canvas, draft: &QuickActionDraft, save_label: &str, area: Rect) -> f32 {
    c.s.rect(Rect::new(area.x, area.y, area.w, 1.0), c.ui().border, 0.0);
    let y = area.y + 12.0;
    let save_w = button_width(c, save_label);
    let save_btn = Btn { label: save_label, tip: "Save quick action", hit: Hit::Save, tone: Tone::Primary };
    draw_button_with_tip(c, Rect::new(area.x, y, save_w, BUTTON), save_btn);
    let cancel_w = button_width(c, "Cancel");
    let cancel_btn = Btn { label: "Cancel", tip: "Cancel quick action", hit: Hit::Cancel, tone: Tone::Subtle };
    draw_button_with_tip(c, Rect::new(area.x + save_w + 8.0, y, cancel_w, BUTTON), cancel_btn);
    let Some(action) = &draft.editing else { return y + BUTTON };
    let room = FooterRoom { area, y, left_used: save_w + cancel_w + 16.0 };
    draw_footer_danger_buttons(c, action, draft.is_group(), room)
}

struct FooterRoom {
    area: Rect,
    y: f32,
    left_used: f32,
}

fn draw_footer_danger_buttons(
    c: &mut Canvas,
    action: &crate::model::quick_actions::Action,
    is_group: bool,
    room: FooterRoom,
) -> f32 {
    let del_w = button_width(c, "Delete");
    let del_tip = format!("Delete {}", action.definition.label);
    let del_btn = Btn { label: "Delete", tip: &del_tip, hit: Hit::Delete(action.handle.clone()), tone: Tone::Danger };
    let ug_w = if is_group { button_width(c, "Ungroup") + 8.0 } else { 0.0 };
    let needed = del_w + ug_w;
    let same_row = room.area.w - room.left_used >= needed;
    let (row_y, mut x) =
        if same_row { (room.y, room.area.right() - needed) } else { (room.y + BUTTON + 8.0, room.area.x) };
    if is_group {
        let w = button_width(c, "Ungroup");
        let tip = format!("Ungroup {}", action.definition.label);
        let btn = Btn { label: "Ungroup", tip: &tip, hit: Hit::Ungroup(action.handle.clone()), tone: Tone::Subtle };
        draw_button_with_tip(c, Rect::new(x, row_y, w, BUTTON), btn);
        x += w + 8.0;
    }
    draw_button_with_tip(c, Rect::new(x, row_y, del_w, BUTTON), del_btn);
    row_y + BUTTON
}
