//! Dedicated Group editor in Settings → Quick actions: group name, member
//! list with reorder/remove, inline tabbed "Add directly to this group" picker
//! (`Agents | Snippets | Panels | Extensions | My actions`), icon & colour,
//! surfaces, and footer Save / Cancel / Delete.

use super::form::{
    FieldCopy, draw_form_error, draw_form_footer, draw_label_field, draw_machines_section, draw_surfaces_section,
};
use super::icons::draw_icon_section;
use super::{
    CARD_RADIUS, Hit, IconBtn, PAD, SMALL_BTN, SegItem, draw_grip, draw_icon_btn, draw_section_label,
    draw_segmented_bar, fitted_text, pill_width, shown_text,
};
use crate::model::layout::Rect;
use crate::model::quick_actions::{GroupAddTab, Placed, QuickActionDraft};
use crate::model::workspace::Workspace;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::quick_actions::draw_action_look;
use crate::ui::scene::{Target, over};
use crate::ui::text::Face;

const MEMBER_ROW: f32 = 34.0;

struct MemberSlot {
    index: usize,
    total: usize,
}

struct Chip<'a> {
    text: &'a str,
    name: &'a str,
    placed: &'a Placed,
    added: bool,
}

/// Draw the dedicated Group editor card in `column`; returns bottom y.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, column: Rect) -> f32 {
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
    let mut y = draw_group_heading(c, draft, inner.x, inner.y, inner.w) + 10.0;
    let copy = FieldCopy { caption: "Group name", placeholder: "e.g. Agents" };
    y = draw_label_field(c, w, draft, copy, Rect::new(inner.x, y, inner.w, 0.0)) + 12.0;
    y = draw_members_section(c, w, draft, Rect::new(inner.x, y, inner.w, 0.0)) + 10.0;
    y = draw_direct_picker(c, w, draft, Rect::new(inner.x, y, inner.w, 0.0)) + 12.0;
    y = draw_icon_section(c, w, draft, Rect::new(inner.x, y, inner.w, 0.0)) + 12.0;
    y = draw_surfaces_section(c, draft, inner.x, y, inner.w) + 12.0;
    y = draw_machines_section(c, w, draft, Rect::new(inner.x, y, inner.w, 0.0)) + 10.0;
    y = draw_form_error(c, draft, inner.x, y, inner.w);
    y = draw_form_footer(c, draft, "Save group", Rect::new(inner.x, y, inner.w, 0.0)) + PAD;
    if let Some(crate::ui::scene::Item::Rect { rect, .. }) = c.s.items.get_mut(start) {
        rect.h = y - column.y;
    }
    y
}

fn draw_group_heading(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let ui = c.ui();
    let heading = if draft.editing.is_some() { "Edit group" } else { "New group" };
    let title = Type { face: Face::UiSemibold, size: c.look.ui_size * 15.0 / 13.0, colour: ui.text };
    c.text(Rect::new(x, y, width - 110.0, 22.0), title, shown_text(c, heading));
    let chip = "Hover dropdown";
    let chip_t = Type { face: Face::UiSemibold, size: c.look.ui_size * 10.5 / 13.0, colour: ui.accent };
    let cw = c.measure(chip_t, chip) + 14.0;
    let at = Rect::new(x + width - cw, y + 1.0, cw, 20.0);
    c.s.boxed(at, over(ui.accent.with_alpha(0.14), ui.pane), ui.accent.with_alpha(0.4), 1.0, 10.0);
    c.text(Rect::new(at.x + 7.0, at.y, cw - 14.0, at.h), chip_t, shown_text(c, chip));
    y + 24.0
}

fn draw_members_section(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, area: Rect) -> f32 {
    let heading = format!("Items in this group ({})", draft.items.len());
    let y = draw_section_label(c, &heading, area.x, area.y, area.w);
    let ui = c.ui();
    let box_h = if draft.items.is_empty() { 40.0 } else { draft.items.len() as f32 * MEMBER_ROW + 10.0 };
    let box_r = Rect::new(area.x, y, area.w, box_h);
    c.s.boxed(box_r, ui.field, ui.border, 1.0, 10.0);
    if draft.items.is_empty() {
        let note = Type { face: Face::Ui, size: c.look.ui_size * 11.5 / 13.0, colour: ui.muted };
        fitted_text(
            c,
            Rect::new(box_r.x + 12.0, box_r.y, box_r.w - 24.0, box_r.h),
            note,
            "No items yet. Click any agent, snippet, panel, or action below.",
        );
        return box_r.bottom();
    }
    let total = draft.items.len();
    let mut ry = box_r.y + 5.0;
    for (i, item) in draft.items.iter().enumerate() {
        let row = Rect::new(box_r.x + 6.0, ry, box_r.w - 12.0, MEMBER_ROW);
        draw_member_row(c, w, item, MemberSlot { index: i, total }, row);
        ry += MEMBER_ROW;
    }
    box_r.bottom()
}

fn draw_member_row(c: &mut Canvas, w: &Workspace, item: &Placed, slot: MemberSlot, row: Rect) {
    let (name, sub, look) = super::lists::describe_placed(w, item);
    draw_grip(c, row.x + 6.0, row.y + row.h / 2.0);
    if let Some(look) = look {
        draw_action_look(c, &look, Rect::new(row.x + 18.0, row.y + (row.h - 15.0) / 2.0, 15.0, 15.0), false);
    }
    let btn_y = row.y + (row.h - SMALL_BTN) / 2.0;
    let rem = Rect::new(row.right() - SMALL_BTN, btn_y, SMALL_BTN, SMALL_BTN);
    let down = Rect::new(rem.x - 26.0, btn_y, SMALL_BTN, SMALL_BTN);
    let up = Rect::new(down.x - 26.0, btn_y, SMALL_BTN, SMALL_BTN);
    let text_x = row.x + 40.0;
    let text_w = (up.x - 6.0 - text_x).max(0.0);
    let main_t = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().text };
    fitted_text(c, Rect::new(text_x, row.y, text_w, row.h), main_t, &format!("{name} · {sub}"));
    if slot.index > 0 {
        let tip = format!("Move {name} up in group");
        draw_icon_btn(
            c,
            up,
            IconBtn { glyph: "↑", tip: &tip, hit: Hit::GroupMoveItem(slot.index, slot.index - 1), danger: false },
        );
    }
    if slot.index + 1 < slot.total {
        let tip = format!("Move {name} down in group");
        draw_icon_btn(
            c,
            down,
            IconBtn { glyph: "↓", tip: &tip, hit: Hit::GroupMoveItem(slot.index, slot.index + 1), danger: false },
        );
    }
    let tip = format!("Remove {name} from group");
    draw_icon_btn(c, rem, IconBtn { glyph: "×", tip: &tip, hit: Hit::GroupRemoveItem(slot.index), danger: true });
}

fn draw_direct_picker(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, area: Rect) -> f32 {
    let ui = c.ui();
    let start = c.s.items.len();
    c.s.boxed(Rect::new(area.x, area.y, area.w, 10.0), over(ui.text.with_alpha(0.02), ui.pane), ui.border, 1.0, 11.0);
    let pad = 10.0;
    let ix = area.x + pad;
    let iw = area.w - 2.0 * pad;
    let mut y = draw_section_label(c, "Add directly to this group", ix, area.y + pad, iw);
    let tabs: Vec<SegItem> = GroupAddTab::ALL
        .into_iter()
        .map(|t| SegItem {
            label: t.label().into(),
            tip: format!("Group picker: {}", t.label()),
            hit: Hit::GroupAddTab(t),
            active: draft.group_add_tab == t,
        })
        .collect();
    y = draw_segmented_bar(c, Rect::new(ix, y, iw, 0.0), &tabs) + 8.0;
    let editing = draft.editing.as_ref().map(|a| a.handle.as_str());
    let candidates = w.group_tab_candidates(draft.group_add_tab, editing);
    y = draw_candidate_chips(c, draft, &candidates, Rect::new(ix, y, iw, 0.0)) + pad;
    if let Some(crate::ui::scene::Item::Rect { rect, .. }) = c.s.items.get_mut(start) {
        rect.h = y - area.y;
    }
    y
}

fn draw_candidate_chips(c: &mut Canvas, draft: &QuickActionDraft, candidates: &[(Placed, String)], area: Rect) -> f32 {
    if candidates.is_empty() {
        let msg = match draft.group_add_tab {
            GroupAddTab::Snippets => "No saved snippets yet. Create one in Settings → Snippets first.",
            GroupAddTab::Extensions => "No extensions installed yet.",
            GroupAddTab::Actions => "No standalone actions yet.",
            _ => "Nothing available in this category.",
        };
        let set = Type { face: Face::Ui, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().muted };
        fitted_text(c, Rect::new(area.x, area.y, area.w, 22.0), set, msg);
        return area.y + 24.0;
    }
    let (mut cx, mut cy) = (area.x, area.y);
    let max_x = area.right();
    let chip_h = 28.0;
    for (placed, name) in candidates {
        let added = draft.items.contains(placed);
        let text = if added { format!("✓ {name}") } else { format!("+ {name}") };
        let cw = pill_width(c, &text).min(area.w);
        if cx > area.x && cx + cw > max_x {
            cx = area.x;
            cy += chip_h + 6.0;
        }
        draw_candidate_chip(c, Rect::new(cx, cy, cw, chip_h), Chip { text: &text, name, placed, added });
        cx += cw + 6.0;
    }
    cy + chip_h
}

fn draw_candidate_chip(c: &mut Canvas, at: Rect, chip: Chip<'_>) {
    let ui = c.ui();
    let target = Target::QuickActionsSettings(Hit::GroupAddItem(chip.placed.clone()));
    let hovered = !chip.added && c.look.hover.as_ref() == Some(&target);
    let (fill, border, colour) = if chip.added {
        (over(ui.text.with_alpha(0.03), ui.pane), ui.border.with_alpha(0.5), ui.muted)
    } else if hovered {
        (over(ui.accent.with_alpha(0.16), ui.pane), ui.accent.with_alpha(0.5), ui.text)
    } else {
        (ui.pane, ui.border, ui.secondary)
    };
    c.s.boxed(at, fill, border, 1.0, 8.0);
    let set = Type { face: Face::UiMedium, size: c.look.ui_size * 11.5 / 13.0, colour };
    fitted_text(c, Rect::new(at.x + 8.0, at.y, (at.w - 16.0).max(0.0), at.h), set, chip.text);
    if !chip.added {
        c.s.hit_area(at, target, shown_text(c, format!("Add {} to group", chip.name)));
    }
}
