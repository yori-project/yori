//! Placed actions list (reorder + remove) and "Not on this surface" add list
//! in Settings → Quick actions.

use super::{CARD_RADIUS, GAP, Hit, PAD, ROW_RADIUS, draw_pill, draw_section_label};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Builtin, Machines, Placed};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{ActionLook, PressedAt};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::quick_actions::draw_action_look;
use crate::ui::scene::{Target, over};
use crate::ui::text::Face;

const ROW_H: f32 = 42.0;

/// Draw placed rows for the active surface and "Not on this surface" below;
/// returns bottom y.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let surface = w.quick_actions.surface;
    let placed = w.quick_actions.file.surfaces.list(surface);
    let mut y = draw_placed_card(c, w, placed, column) + GAP;
    let unplaced = w.unplaced_for(surface);
    y = draw_unplaced_card(c, w, &unplaced, Rect { y, ..column });
    y
}

fn draw_placed_card(c: &mut Canvas, w: &Workspace, placed: &[Placed], column: Rect) -> f32 {
    let rows_h = if placed.is_empty() { 36.0 } else { placed.len() as f32 * ROW_H };
    let card = Rect::new(column.x, column.y, column.w, 34.0 + rows_h + PAD);
    let ui = c.ui();
    c.s.rect(card, over(ui.text.with_alpha(0.035), ui.pane), CARD_RADIUS);
    let mut y = draw_section_label(c, "On this surface", card.x + PAD, card.y + 10.0, card.w - 2.0 * PAD);
    if placed.is_empty() {
        let note = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: ui.muted };
        c.text(
            Rect::new(card.x + PAD, y, card.w - 2.0 * PAD, 28.0),
            note,
            "None placed yet. Add one below or create a new quick action.",
        );
        return card.bottom();
    }
    let count = placed.len();
    for (i, item) in placed.iter().enumerate() {
        let at = Rect::new(card.x + 8.0, y, card.w - 16.0, ROW_H);
        draw_placed_row(c, w, item, i, count, at);
        y += ROW_H;
    }
    card.bottom()
}

fn draw_placed_row(c: &mut Canvas, w: &Workspace, item: &Placed, index: usize, total: usize, at: Rect) {
    let ui = c.ui();
    let editing = match (&w.quick_actions.draft, item) {
        (Some(d), Placed::Action(id)) => d.editing.as_ref().is_some_and(|a| a.handle == *id),
        _ => false,
    };
    let selected =
        w.quick_actions_shown() && w.quick_actions.draft.is_none() && w.quick_actions.row.as_ref() == Some(item);
    let edit_target = match item {
        Placed::Action(id) => Some(Target::QuickActionsSettings(Hit::Edit(id.clone()))),
        _ => None,
    };
    let hovered = edit_target.as_ref().is_some_and(|t| c.look.hover.as_ref() == Some(t));
    if editing || selected || hovered {
        let alpha = if editing || selected { 0.1 } else { 0.06 };
        c.s.rect(at, over(ui.text.with_alpha(alpha), ui.pane), ROW_RADIUS);
    }
    let (name, sub, look) = describe_placed(w, item);
    if let Some(look) = look {
        let icon = Rect::new(at.x + 8.0, at.y + (at.h - 15.0) / 2.0, 15.0, 15.0);
        draw_action_look(c, &look, icon, false);
    }
    let btn_y = at.y + (at.h - 24.0) / 2.0;
    let rem = Rect::new(at.right() - 68.0, btn_y, 62.0, 24.0);
    let down = Rect::new(rem.x - 28.0, btn_y, 24.0, 24.0);
    let up = Rect::new(down.x - 28.0, btn_y, 24.0, 24.0);
    let text_x = at.x + 30.0;
    let text_w = (up.x - 8.0 - text_x).max(0.0);
    let main_t = Type { face: Face::UiMedium, size: c.look.ui_size * 12.5 / 13.0, colour: ui.text };
    c.fitted(Rect::new(text_x, at.y + 4.0, text_w, 18.0), main_t, &name);
    let sub_t = Type { face: Face::Ui, size: c.look.ui_size * 11.0 / 13.0, colour: ui.muted };
    c.fitted(Rect::new(text_x, at.y + 21.0, text_w, 16.0), sub_t, &sub);
    if let Some(target) = edit_target {
        c.s.hit_area(Rect::new(at.x, at.y, up.x - at.x - 4.0, at.h), target, format!("Edit {name}"));
    }
    if index > 0 {
        draw_pill(c, up, "↑", Hit::MoveUp(index), false, &format!("Move {name} up"));
    }
    if index + 1 < total {
        draw_pill(c, down, "↓", Hit::MoveDown(index), false, &format!("Move {name} down"));
    }
    draw_pill(c, rem, "Remove", Hit::Remove(item.clone()), false, &format!("Remove {name}"));
}

fn draw_unplaced_card(c: &mut Canvas, w: &Workspace, unplaced: &[Placed], column: Rect) -> f32 {
    if unplaced.is_empty() {
        return column.y;
    }
    let card = Rect::new(column.x, column.y, column.w, 34.0 + unplaced.len() as f32 * 36.0 + PAD);
    let ui = c.ui();
    c.s.rect(card, over(ui.text.with_alpha(0.025), ui.pane), CARD_RADIUS);
    let mut y = draw_section_label(c, "Not on this surface", card.x + PAD, card.y + 10.0, card.w - 2.0 * PAD);
    for item in unplaced {
        let at = Rect::new(card.x + 8.0, y, card.w - 16.0, 34.0);
        let (name, sub, look) = describe_placed(w, item);
        if let Some(look) = look {
            draw_action_look(c, &look, Rect::new(at.x + 8.0, at.y + 10.0, 14.0, 14.0), false);
        }
        let add = Rect::new(at.right() - 56.0, at.y + 5.0, 50.0, 24.0);
        let title_t = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: ui.secondary };
        c.fitted(
            Rect::new(at.x + 28.0, at.y, (add.x - at.x - 36.0).max(0.0), at.h),
            title_t,
            &format!("{name} · {sub}"),
        );
        if let Placed::Action(id) = item {
            c.s.hit_area(
                Rect::new(at.x, at.y, add.x - at.x - 4.0, at.h),
                Target::QuickActionsSettings(Hit::Edit(id.clone())),
                format!("Edit {name}"),
            );
        }
        draw_pill(c, add, "Add", Hit::Add(item.clone()), false, &format!("Add {name}"));
        y += 36.0;
    }
    card.bottom()
}

pub(super) fn describe_placed(w: &Workspace, item: &Placed) -> (String, String, Option<ActionLook>) {
    let machine = w.preview_machine();
    let preview = w.quick_buttons(w.quick_actions.surface, &PressedAt::NewTabMenu(machine));
    let look = preview.into_iter().find(|b| b.placed == *item).map(|b| b.look);
    match item {
        Placed::Action(id) => match w.quick_actions.file.find(id) {
            Some(action) => {
                let machines = match &action.definition.machines {
                    Machines::Every => String::new(),
                    Machines::Only(names) => format!(" · only on {}", names.join(", ")),
                };
                let kind = match &action.definition.does {
                    crate::model::quick_actions::Does::Group { items, .. } => {
                        let unit = if items.len() == 1 { "item" } else { "items" };
                        format!("group ({} {unit})", items.len())
                    }
                    other => other.kind().into(),
                };
                (action.definition.label.clone(), format!("{kind}{machines}"), look)
            }
            None => (id.clone(), "missing action".into(), look),
        },
        Placed::FavouriteAgent => ("Favourite agent".into(), "built-in".into(), look),
        Placed::Builtin(b) => (builtin_label(*b).into(), "built-in".into(), look),
    }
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
