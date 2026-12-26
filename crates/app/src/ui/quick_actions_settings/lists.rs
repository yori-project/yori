//! Placed actions list (drag-to-reorder + compact controls) and "Add existing"
//! library list in Settings → Quick actions.

use super::drag_drop::{DropAction, RowBand, drag_drop_target, reorder_line_y};
use super::{
    Btn, CARD_RADIUS, GAP, Hit, IconBtn, PAD, ROW_RADIUS, SMALL_BTN, Tone, draw_button_with_tip, draw_grip,
    draw_icon_btn, fitted_text, shown_text,
};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Builtin, Does, Machines, Placed, REPOSITORIES, Surface, Tint};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{ActionLook, panel_title};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::quick_actions::draw_action_look;
use crate::ui::scene::{Target, over};
use crate::ui::text::Face;

const ROW_H: f32 = 48.0;
const LIB_ROW_H: f32 = 40.0;

/// Draw placed rows for the active surface and "Add existing" below; returns bottom y.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let surface = w.quick_actions.surface;
    let placed = w.quick_actions.file.surfaces.list(surface);
    let y = draw_placed_card(c, w, surface, placed, column) + GAP;
    let unplaced = w.unplaced_for(surface);
    draw_unplaced_card(c, w, surface, &unplaced, Rect { y, ..column })
}

fn draw_placed_card(c: &mut Canvas, w: &Workspace, surface: Surface, placed: &[Placed], column: Rect) -> f32 {
    let rows_h = if placed.is_empty() { 40.0 } else { placed.len() as f32 * ROW_H };
    let card = Rect::new(column.x, column.y, column.w, 40.0 + rows_h + PAD);
    let ui = c.ui();
    c.s.boxed(card, over(ui.text.with_alpha(0.035), ui.pane), ui.border, 1.0, CARD_RADIUS);
    let mut y = draw_card_header(
        c,
        &format!("On {}", surface.label()),
        if placed.is_empty() { "" } else { "Drag onto row = group · edge = reorder" },
        card,
    );
    if placed.is_empty() {
        let note = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: ui.muted };
        fitted_text(
            c,
            Rect::new(card.x + PAD, y, card.w - 2.0 * PAD, 32.0),
            note,
            "Nothing placed yet. Click + New group, + New action, or add one below.",
        );
        return card.bottom();
    }
    let drag_state = active_drag_state(c, w, surface, placed, y);
    let count = placed.len();
    for (i, item) in placed.iter().enumerate() {
        let at = Rect::new(card.x + 8.0, y, card.w - 16.0, ROW_H);
        draw_placed_row(c, w, item, RowSlot { index: i, total: count, drag: &drag_state }, at);
        y += ROW_H;
    }
    if let Some(line_y) = drag_state.reorder_line {
        draw_reorder_line(c, card.x + 12.0, card.w - 24.0, line_y);
    }
    card.bottom()
}

struct DragVisual {
    dragged: Option<Placed>,
    group_target: Option<Placed>,
    reorder_line: Option<f32>,
}

fn active_drag_state(c: &Canvas, w: &Workspace, surface: Surface, placed: &[Placed], list_y: f32) -> DragVisual {
    let empty = DragVisual { dragged: None, group_target: None, reorder_line: None };
    let Some((drag_surface, dragged)) = c.look.form.as_ref().and_then(|f| f.quick_drag) else { return empty };
    if drag_surface != surface {
        return empty;
    }
    let (_, py) = c.look.pointer;
    let bands: Vec<RowBand<'_>> = placed
        .iter()
        .enumerate()
        .map(|(i, p)| RowBand { placed: p, top: list_y + i as f32 * ROW_H, bottom: list_y + (i + 1) as f32 * ROW_H })
        .collect();
    let dragged_is_group = is_group_item(w, dragged);
    match drag_drop_target(&bands, dragged, dragged_is_group, py) {
        Some(DropAction::GroupOnto(target)) => {
            DragVisual { dragged: Some(dragged.clone()), group_target: Some(target), reorder_line: None }
        }
        Some(DropAction::Reorder(dest)) => DragVisual {
            dragged: Some(dragged.clone()),
            group_target: None,
            reorder_line: reorder_line_y(&bands, dragged, dest),
        },
        None => DragVisual { dragged: Some(dragged.clone()), ..empty },
    }
}

fn is_group_item(w: &Workspace, item: &Placed) -> bool {
    matches!(item, Placed::Action(id) if w.quick_actions.file.find(id).is_some_and(|a| a.definition.does.is_group()))
}

fn draw_reorder_line(c: &mut Canvas, x: f32, width: f32, y: f32) {
    let accent = c.ui().accent;
    c.s.rect(Rect::new(x, y - 1.25, width, 2.5), accent, 1.25);
    c.s.dot(x, y, 4.0, accent);
}

struct RowSlot<'a> {
    index: usize,
    total: usize,
    drag: &'a DragVisual,
}

fn draw_card_header(c: &mut Canvas, title: &str, hint: &str, card: Rect) -> f32 {
    let ui = c.ui();
    let title_t = Type { face: Face::UiSemibold, size: c.look.ui_size * 11.5 / 13.0, colour: ui.muted };
    let x = card.x + PAD;
    let y = card.y + 12.0;
    c.text(Rect::new(x, y, card.w - 2.0 * PAD, 18.0), title_t, shown_text(c, title.to_uppercase()));
    if !hint.is_empty() {
        let hint_t = Type { face: Face::Ui, size: c.look.ui_size * 11.0 / 13.0, colour: ui.muted };
        let hw = c.measure(hint_t, hint);
        if hw + 140.0 < card.w {
            c.text(Rect::new(card.right() - PAD - hw, y, hw, 18.0), hint_t, shown_text(c, hint));
        }
    }
    card.y + 38.0
}

fn draw_placed_row(c: &mut Canvas, w: &Workspace, item: &Placed, slot: RowSlot<'_>, at: Rect) {
    let ui = c.ui();
    let is_drop_target = slot.drag.group_target.as_ref() == Some(item);
    let is_dragged = slot.drag.dragged.as_ref() == Some(item);
    let target_is_group = is_group_item(w, item);
    let editing = match (&w.quick_actions.draft, item) {
        (Some(d), Placed::Action(id)) => d.editing.as_ref().is_some_and(|a| a.handle == *id),
        _ => false,
    };
    let selected =
        w.quick_actions_shown() && w.quick_actions.draft.is_none() && w.quick_actions.row.as_ref() == Some(item);
    let row_target = Target::QuickActionsSettings(Hit::Row(item.clone()));
    let hovered = slot.drag.dragged.is_none() && c.look.hover.as_ref() == Some(&row_target);
    draw_row_backdrop(
        c,
        at,
        RowVisual { is_drop_target, target_is_group, is_dragged, editing, lit: selected || hovered },
    );
    draw_grip(c, at.x + 10.0, at.y + at.h / 2.0);
    let (name, sub, look) = describe_placed(w, item);
    if let Some(look) = look {
        let icon = Rect::new(at.x + 22.0, at.y + (at.h - 18.0) / 2.0, 18.0, 18.0);
        draw_action_look(c, &look, icon, is_dragged);
    }
    if is_drop_target {
        draw_drop_badge(c, at, &name, target_is_group);
    }
    let btn_y = at.y + (at.h - SMALL_BTN) / 2.0;
    let rem = Rect::new(at.right() - 30.0, btn_y, SMALL_BTN, SMALL_BTN);
    let down = Rect::new(rem.x - 28.0, btn_y, SMALL_BTN, SMALL_BTN);
    let up = Rect::new(down.x - 28.0, btn_y, SMALL_BTN, SMALL_BTN);
    let text_x = at.x + 48.0;
    let right_limit = if is_drop_target { at.right() - 128.0 } else { up.x - 8.0 };
    let text_w = (right_limit - text_x).max(0.0);
    let main_t = Type {
        face: Face::UiMedium,
        size: c.look.ui_size * 12.5 / 13.0,
        colour: if is_dragged { ui.muted } else { ui.text },
    };
    fitted_text(c, Rect::new(text_x, at.y + 6.0, text_w, 18.0), main_t, &name);
    let sub_t = Type { face: Face::Ui, size: c.look.ui_size * 11.0 / 13.0, colour: ui.muted };
    fitted_text(c, Rect::new(text_x, at.y + 24.0, text_w, 16.0), sub_t, &sub);
    let label = match item {
        Placed::Action(_) => format!("Edit {name}"),
        _ => format!("Reorder {name}"),
    };
    c.s.hit_area(Rect::new(at.x, at.y, (up.x - at.x - 4.0).max(0.0), at.h), row_target, shown_text(c, label));
    if !is_drop_target {
        draw_row_controls(c, item, &name, &slot, RowBtns { up, down, rem });
    }
}

struct RowVisual {
    is_drop_target: bool,
    target_is_group: bool,
    is_dragged: bool,
    editing: bool,
    lit: bool,
}

struct RowBtns {
    up: Rect,
    down: Rect,
    rem: Rect,
}

fn draw_row_backdrop(c: &mut Canvas, at: Rect, v: RowVisual) {
    let ui = c.ui();
    if v.is_drop_target {
        let tint = if v.target_is_group { Tint::Green.colour(&c.look.theme.ui) } else { ui.accent };
        c.s.boxed(at, over(tint.with_alpha(0.16), ui.pane), tint, 1.5, ROW_RADIUS);
    } else if v.is_dragged {
        c.s.boxed(at, over(ui.text.with_alpha(0.025), ui.pane), ui.border, 1.0, ROW_RADIUS);
    } else if v.editing {
        c.s.boxed(at, over(ui.accent.with_alpha(0.14), ui.pane), ui.accent.with_alpha(0.45), 1.0, ROW_RADIUS);
    } else if v.lit {
        c.s.rect(at, over(ui.text.with_alpha(0.08), ui.pane), ROW_RADIUS);
    }
}

fn draw_drop_badge(c: &mut Canvas, at: Rect, target_name: &str, target_is_group: bool) {
    let ui = c.ui();
    let label = if target_is_group { format!("+ Add to {target_name}") } else { "Drop to group".into() };
    let bg = if target_is_group { Tint::Green.colour(&c.look.theme.ui) } else { ui.accent };
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size * 10.5 / 13.0, colour: ui.text_on_accent };
    let w = (c.measure(set, &label) + 16.0).min(120.0);
    let badge = Rect::new(at.right() - w - 8.0, at.y + (at.h - 22.0) / 2.0, w, 22.0);
    c.s.rect(badge, bg, 11.0);
    fitted_text(c, Rect::new(badge.x + 8.0, badge.y, (badge.w - 16.0).max(0.0), badge.h), set, &label);
}

fn draw_row_controls(c: &mut Canvas, item: &Placed, name: &str, slot: &RowSlot<'_>, btns: RowBtns) {
    if slot.index > 0 {
        let tip = format!("Move {name} up");
        draw_icon_btn(c, btns.up, IconBtn { glyph: "↑", tip: &tip, hit: Hit::MoveUp(item.clone()), danger: false });
    }
    if slot.index + 1 < slot.total {
        let tip = format!("Move {name} down");
        draw_icon_btn(c, btns.down, IconBtn { glyph: "↓", tip: &tip, hit: Hit::MoveDown(item.clone()), danger: false });
    }
    let tip = format!("Remove {name}");
    draw_icon_btn(c, btns.rem, IconBtn { glyph: "×", tip: &tip, hit: Hit::Remove(item.clone()), danger: true });
}

fn draw_unplaced_card(c: &mut Canvas, w: &Workspace, surface: Surface, unplaced: &[Placed], column: Rect) -> f32 {
    if unplaced.is_empty() {
        return column.y;
    }
    let card = Rect::new(column.x, column.y, column.w, 40.0 + unplaced.len() as f32 * LIB_ROW_H + PAD);
    let ui = c.ui();
    c.s.boxed(card, over(ui.text.with_alpha(0.025), ui.pane), ui.border, 1.0, CARD_RADIUS);
    let mut y = draw_card_header(c, &format!("Add existing to {}", surface.label()), "Click + to place", card);
    for item in unplaced {
        let at = Rect::new(card.x + 8.0, y, card.w - 16.0, LIB_ROW_H);
        let (name, sub, look) = describe_placed(w, item);
        if let Some(look) = look {
            draw_action_look(c, &look, Rect::new(at.x + 8.0, at.y + (at.h - 16.0) / 2.0, 16.0, 16.0), false);
        }
        let add = Rect::new(at.right() - 60.0, at.y + (at.h - SMALL_BTN) / 2.0, 56.0, SMALL_BTN);
        let text_x = at.x + 32.0;
        let text_w = (add.x - 8.0 - text_x).max(0.0);
        let main_t = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: ui.secondary };
        fitted_text(c, Rect::new(text_x, at.y + 4.0, text_w, 16.0), main_t, &name);
        let sub_t = Type { face: Face::Ui, size: c.look.ui_size * 10.5 / 13.0, colour: ui.muted };
        fitted_text(c, Rect::new(text_x, at.y + 20.0, text_w, 15.0), sub_t, &sub);
        if let Placed::Action(id) = item {
            c.s.hit_area(
                Rect::new(at.x, at.y, (add.x - at.x - 4.0).max(0.0), at.h),
                Target::QuickActionsSettings(Hit::Edit(id.clone())),
                shown_text(c, format!("Edit {name}")),
            );
        }
        let tip = format!("Add {name}");
        draw_button_with_tip(
            c,
            add,
            Btn { label: "+ Add", tip: &tip, hit: Hit::Add(item.clone()), tone: Tone::Subtle },
        );
        y += LIB_ROW_H;
    }
    card.bottom()
}

pub(super) fn describe_placed(w: &Workspace, item: &Placed) -> (String, String, Option<ActionLook>) {
    let look = w.preview_look_of(item);
    match item {
        Placed::Action(id) => describe_action(w, id, look),
        Placed::FavouriteAgent => ("Favourite agent".into(), "built-in".into(), look),
        Placed::Builtin(b) => (builtin_label(*b).into(), "built-in".into(), look),
        Placed::Agent(id) => {
            let name = w.catalog.get(id).map_or_else(|| id.clone(), |e| e.name.clone());
            (name, "Agent · new tab".into(), look)
        }
        Placed::Panel(p) => (panel_title(*p).into(), "Panel".into(), look),
        Placed::Snippet(id) => {
            let name = w.snippets.find(id).map_or_else(|| id.clone(), |s| s.name.clone());
            (name, "Snippet".into(), look)
        }
        Placed::Extension(repo) => {
            let name = w
                .extensions
                .iter()
                .find(|e| e.repository.strip_prefix(REPOSITORIES) == Some(repo.as_str()))
                .map_or_else(|| repo.rsplit('/').next().unwrap_or(repo).to_string(), |e| e.name.clone());
            (name, "Extension".into(), look)
        }
    }
}

fn describe_action(w: &Workspace, id: &str, look: Option<ActionLook>) -> (String, String, Option<ActionLook>) {
    let Some(action) = w.quick_actions.file.find(id) else {
        return (id.into(), "missing action".into(), look);
    };
    let machines = match &action.definition.machines {
        Machines::Every => String::new(),
        Machines::Only(names) => format!(" · only on {}", names.join(", ")),
    };
    let sub = match &action.definition.does {
        Does::Group { items, .. } => {
            let names: Vec<String> = items.iter().take(4).map(|p| describe_placed(w, p).0).collect();
            let preview = if names.is_empty() { "empty group".into() } else { names.join(" · ") };
            format!("Group ({}) · {preview}{machines}", items.len())
        }
        other => format!("{}{machines}", other.kind()),
    };
    (action.definition.label.clone(), sub, look)
}

fn builtin_label(b: Builtin) -> &'static str {
    match b {
        Builtin::NewTerminal => "New terminal",
        Builtin::OpenEditor => "Open in editor",
        Builtin::CopyPath => "Copy path",
        Builtin::PinToggle => "Pin / unpin",
        Builtin::SplitDown => "Split down",
        Builtin::KeepTerminal => "Keep terminal",
        Builtin::Find => "Find in pane",
    }
}
