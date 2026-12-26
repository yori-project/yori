//! Inline editor form for creating or editing a quick action in Settings →
//! Quick actions: label, kind, target, pane execution mode, snippet-only icon
//! & tint picker (+ custom SVG/PNG), surfaces, and machine filter.

use super::{BUTTON, CARD_RADIUS, Hit, PAD, draw_pill, draw_section_label, fitted_text, pill_width, shown_text};
use crate::model::layout::Rect;
use crate::model::quick_actions::{
    ActionKind, Builtin, ChosenIcon, Glyph, InPane, Panel, QuickActionDraft, Surface, Tint,
};
use crate::model::workspace::Workspace;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::quick_actions::{draw_glyph, draw_user_icon};
use crate::ui::scene::{Target, over};
use crate::ui::text::Face;

/// Draw the quick action editor card in `column`; returns bottom y.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, column: Rect) -> f32 {
    let ui = c.ui();
    let start = c.s.items.len();
    // Reserve background rect; filled after we measure height.
    c.s.rect(Rect::new(column.x, column.y, column.w, 10.0), over(ui.text.with_alpha(0.04), ui.pane), CARD_RADIUS);
    let inner = Rect::new(column.x + PAD, column.y + PAD, column.w - 2.0 * PAD, 0.0);
    let heading = if draft.editing.is_some() { "Edit quick action" } else { "New quick action" };
    let mut y = draw_form_header(c, draft, heading, inner.x, inner.y, inner.w) + 6.0;
    y = draw_label_field(c, w, draft, inner.x, y, inner.w) + 6.0;
    y = draw_kind_row(c, draft, inner.x, y, inner.w) + 6.0;
    y = draw_target_section(c, w, draft, inner.x, y, inner.w) + 6.0;
    y = draw_in_pane_section(c, draft, inner.x, y, inner.w);
    y = draw_icon_section(c, w, draft, inner.x, y, inner.w) + 6.0;
    y = draw_surfaces_section(c, draft, inner.x, y, inner.w) + 6.0;
    y = draw_machines_section(c, w, draft, inner.x, y, inner.w) + PAD;
    if let Some(crate::ui::scene::Item::Rect { rect, .. }) = c.s.items.get_mut(start) {
        rect.h = y - column.y;
    }
    y
}

fn draw_form_header(c: &mut Canvas, draft: &QuickActionDraft, heading: &str, x: f32, y: f32, width: f32) -> f32 {
    let mut bottom = draw_section_label(c, heading, x, y, width);
    let save_w = pill_width(c, "Save");
    draw_pill(c, Rect::new(x, bottom, save_w, BUTTON), "Save", Hit::Save, true, "Save quick action");
    let cancel_w = pill_width(c, "Cancel");
    draw_pill(
        c,
        Rect::new(x + save_w + 6.0, bottom, cancel_w, BUTTON),
        "Cancel",
        Hit::Cancel,
        false,
        "Cancel quick action",
    );
    if let Some(action) = &draft.editing {
        let del_w = pill_width(c, "Delete");
        draw_pill(
            c,
            Rect::new(x + save_w + cancel_w + 12.0, bottom, del_w, BUTTON),
            "Delete",
            Hit::Delete(action.handle.clone()),
            false,
            &format!("Delete {}", action.definition.label),
        );
    }
    bottom += BUTTON;
    if let Some(err) = &draft.error {
        bottom += 4.0;
        let set = Type { face: Face::Ui, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().needs_you_text };
        fitted_text(c, Rect::new(x, bottom, width, 18.0), set, err);
        bottom += 20.0;
    }
    bottom
}

fn draw_label_field(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let y = draw_section_label(c, "Label", x, y, width);
    let box_r = Rect::new(x, y, width, 30.0);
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
    let text_area = Rect::new(box_r.x + 10.0, box_r.y, (box_r.w - 20.0).max(0.0), box_r.h);
    draw_label_selection(c, draft, set, text_area, &text);
    let shown = if text.is_empty() && !focused { "e.g. Run tests".into() } else { text.clone() };
    fitted_text(c, text_area, set, &shown);
    if focused {
        draw_label_caret_and_ime(c, draft, set, text_area, &text);
    }
    c.s.hit_area(box_r, Target::QuickActionsSettings(Hit::LabelField), shown_text(c, "Label"));
    box_r.bottom()
}

fn draw_label_selection(c: &mut Canvas, draft: &QuickActionDraft, set: Type, area: Rect, text: &str) {
    for (from, to) in draft.label.editor.selection_spans_on_line(0) {
        let before: String = text.chars().take(from).collect();
        let selected: String = text.chars().skip(from).take(to.saturating_sub(from)).collect();
        let sx = area.x + c.measure(set, &before).min(area.w);
        let sw = c.measure(set, &selected).min((area.x + area.w - sx).max(0.0));
        if sw > 0.0 {
            c.s.rect(Rect::new(sx, area.y + 5.0, sw, 20.0), c.look.theme.look.selection, 3.0);
        }
    }
}

fn draw_label_caret_and_ime(c: &mut Canvas, draft: &QuickActionDraft, set: Type, area: Rect, text: &str) {
    let col =
        draft.label.editor.carets_visual().into_iter().find(|(_, _, p)| *p).map_or(text.chars().count(), |(_, c, _)| c);
    let prefix: String = text.chars().take(col).collect();
    let caret_x = area.x + c.measure(set, &prefix).min(area.w);
    let caret_r = Rect::new(caret_x, area.y + 5.0, 1.5, 20.0);
    c.s.cursor = Some(caret_r);
    if let Some(marked) = &draft.label.editor.marked {
        let mw = c.measure(set, marked).min((area.x + area.w - caret_x).max(0.0));
        let box_m = Rect::new(caret_x, area.y + 3.0, mw, 24.0);
        c.s.rect(box_m, c.ui().field, 0.0);
        fitted_text(c, box_m, set, marked);
        c.s.rect(Rect::new(caret_x, box_m.bottom() - 1.5, mw, 1.5), c.ui().accent, 0.0);
    } else if c.look.focused && c.look.blink_on {
        c.s.rect(caret_r, c.ui().accent, 0.0);
    }
}

fn draw_kind_row(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let y = draw_section_label(c, "Kind", x, y, width);
    let choices: Vec<(String, Hit, bool, String)> = ActionKind::ALL
        .into_iter()
        .map(|k| (k.label().into(), Hit::Kind(k), draft.kind == k, format!("Kind: {}", k.label())))
        .collect();
    wrap_pills(c, x, y, width, &choices)
}

fn draw_target_section(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    if draft.kind == ActionKind::Group {
        return draw_group_items_section(c, w, draft, Rect::new(x, y, width, 0.0));
    }
    let y = draw_section_label(c, "Target", x, y, width);
    let options = target_options(w, draft.kind);
    if options.is_empty() {
        let msg = match draft.kind {
            ActionKind::Snippet => "No snippets saved yet. Create one in Settings → Snippets first.",
            ActionKind::Extension => "No extensions installed yet.",
            _ => "No targets available.",
        };
        let set = Type { face: Face::Ui, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().muted };
        c.text(Rect::new(x, y, width, 20.0), set, shown_text(c, msg));
        return y + 22.0;
    }
    let choices: Vec<(String, Hit, bool, String)> = options
        .into_iter()
        .map(|(id, label)| {
            let active = draft.target == id;
            (label.clone(), Hit::Target(id), active, format!("Target: {label}"))
        })
        .collect();
    wrap_pills(c, x, y, width, &choices)
}

fn draw_group_items_section(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, area: Rect) -> f32 {
    let (x, width) = (area.x, area.w);
    let mut y = draw_section_label(c, "Group items", x, area.y, width);
    if draft.items.is_empty() {
        let set = Type { face: Face::Ui, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().muted };
        c.text(Rect::new(x, y, width, 20.0), set, shown_text(c, "No actions in this group yet. Add one below."));
        y += 22.0;
    } else {
        let total = draft.items.len();
        for (i, item) in draft.items.iter().enumerate() {
            let (name, _, _) = super::lists::describe_placed(w, item);
            let row = Rect::new(x, y, width, BUTTON);
            let rem = Rect::new(row.right() - 28.0, y, 28.0, BUTTON);
            let down = Rect::new(rem.x - 28.0, y, 24.0, BUTTON);
            let up = Rect::new(down.x - 28.0, y, 24.0, BUTTON);
            let set = Type { face: Face::UiMedium, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().text };
            fitted_text(c, Rect::new(x + 4.0, y, (up.x - x - 8.0).max(0.0), BUTTON), set, &name);
            if i > 0 {
                draw_pill(c, up, "↑", Hit::GroupMoveItem(i, i - 1), false, &format!("Move {name} up in group"));
            }
            if i + 1 < total {
                draw_pill(c, down, "↓", Hit::GroupMoveItem(i, i + 1), false, &format!("Move {name} down in group"));
            }
            draw_pill(c, rem, "×", Hit::GroupRemoveItem(i), false, &format!("Remove {name} from group"));
            y += BUTTON + 4.0;
        }
    }
    let editing = draft.editing.as_ref().map(|a| a.handle.as_str());
    let addable: Vec<(String, Hit, bool, String)> = w
        .group_candidates(editing)
        .into_iter()
        .filter(|p| !draft.items.contains(p))
        .map(|p| {
            let (name, _, _) = super::lists::describe_placed(w, &p);
            (format!("+ {name}"), Hit::GroupAddItem(p), false, format!("Add {name} to group"))
        })
        .collect();
    if addable.is_empty() {
        return y;
    }
    y = draw_section_label(c, "Add to group", x, y + 4.0, width);
    wrap_pills(c, x, y, width, &addable)
}

fn target_options(w: &Workspace, kind: ActionKind) -> Vec<(String, String)> {
    match kind {
        ActionKind::Snippet => w.snippets.list.iter().map(|s| (s.handle.clone(), s.name.clone())).collect(),
        ActionKind::Agent => {
            let mut out = vec![("favourite".into(), "Favourite agent".into())];
            out.extend(
                w.catalog
                    .entries()
                    .iter()
                    .filter(|e| e.kind == crate::model::catalog::Kind::Agent)
                    .map(|e| (e.id.clone(), e.name.clone())),
            );
            out
        }
        ActionKind::Panel => Panel::ALL.iter().map(|p| (p.word().into(), panel_label(*p).into())).collect(),
        ActionKind::Extension => w
            .extensions
            .iter()
            .filter_map(|e| {
                let repo = e.repository.strip_prefix(crate::model::quick_actions::REPOSITORIES)?;
                Some((repo.to_string(), e.name.clone()))
            })
            .collect(),
        ActionKind::Builtin => Builtin::ALL.iter().map(|b| (b.word().into(), b.word().into())).collect(),
        ActionKind::Group => Vec::new(),
    }
}

fn draw_in_pane_section(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let modes: &[InPane] = match draft.kind {
        ActionKind::Snippet => &InPane::FOR_SNIPPET,
        ActionKind::Agent => &InPane::FOR_AGENT,
        _ => return y,
    };
    let y = draw_section_label(c, "On pane bar", x, y, width);
    let choices: Vec<(String, Hit, bool, String)> = modes
        .iter()
        .copied()
        .map(|m| (m.label().into(), Hit::InPane(m), draft.in_pane == m, format!("In pane: {}", m.label())))
        .collect();
    wrap_pills(c, x, y, width, &choices) + 6.0
}

fn draw_icon_section(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let y = draw_section_label(c, "Icon", x, y, width);
    if !draft.kind.has_icon_picker() {
        let what = if draft.target.is_empty() { draft.kind.label() } else { draft.target.as_str() };
        let note = format!("Automatic icon: uses {what}'s mark");
        let set = Type { face: Face::Ui, size: c.look.ui_size * 11.5 / 13.0, colour: c.ui().muted };
        c.text(Rect::new(x, y, width, 20.0), set, shown_text(c, note));
        return y + 20.0;
    }
    let y = draw_glyph_grid(c, draft, x, y, width) + 6.0;
    let y = draw_tint_row(c, draft, x, y, width) + 6.0;
    draw_custom_icons(c, w, draft, x, y, width)
}

fn draw_glyph_grid(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let ui = c.ui();
    let tint_colour = draft.tint.colour(&c.look.theme.ui);
    let cell = 24.0;
    let (mut cx, mut cy) = (x, y);
    for &glyph in Glyph::ALL {
        if cx > x && cx + cell > x + width {
            cx = x;
            cy += cell + 3.0;
        }
        let at = Rect::new(cx, cy, cell, cell);
        let active = draft.icon == ChosenIcon::Glyph(glyph);
        let target = Target::QuickActionsSettings(Hit::Glyph(glyph));
        let fill = if active { ui.accent.with_alpha(0.22) } else { over(ui.text.with_alpha(0.05), ui.pane) };
        c.s.rect(at, fill, 6.0);
        draw_glyph(
            c.s,
            glyph,
            Rect::new(at.x + 5.0, at.y + 5.0, 14.0, 14.0),
            if active { tint_colour } else { ui.secondary },
        );
        c.s.hit_area(at, target, shown_text(c, format!("Icon: {}", glyph.word())));
        cx += cell + 3.0;
    }
    cy + cell
}

fn draw_tint_row(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let choices: Vec<(String, Hit, bool, String)> = Tint::ALL
        .iter()
        .copied()
        .map(|t| (t.word().into(), Hit::Tint(t), draft.tint == t, format!("Tint: {}", t.word())))
        .collect();
    wrap_pills(c, x, y, width, &choices)
}

fn draw_custom_icons(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let mut cx = x;
    let mut cy = y;
    let ui = c.ui();
    for icon in &w.quick_actions.icons {
        let cell = 30.0;
        if cx > x && cx + cell > x + width {
            cx = x;
            cy += cell + 4.0;
        }
        let at = Rect::new(cx, cy, cell, cell);
        let active = draft.icon == ChosenIcon::File(icon.file.clone());
        let fill = if active { ui.accent.with_alpha(0.22) } else { over(ui.text.with_alpha(0.05), ui.pane) };
        c.s.rect(at, fill, 7.0);
        draw_user_icon(c, &icon.icon, Rect::new(at.x + 7.0, at.y + 7.0, 16.0, 16.0), false);
        c.s.hit_area(
            at,
            Target::QuickActionsSettings(Hit::CustomIcon(icon.file.clone())),
            shown_text(c, format!("Custom icon: {}", icon.file)),
        );
        cx += cell + 4.0;
    }
    let add_w = pill_width(c, "+ Add SVG / PNG…");
    if cx > x && cx + add_w > x + width {
        cx = x;
        cy += 34.0;
    }
    draw_pill(c, Rect::new(cx, cy, add_w, BUTTON), "+ Add SVG / PNG…", Hit::AddIconFile, false, "Add SVG or PNG icon");
    cy + BUTTON
}

fn draw_surfaces_section(c: &mut Canvas, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let y = draw_section_label(c, "Show on", x, y, width);
    let choices: Vec<(String, Hit, bool, String)> = Surface::UI_ORDER
        .into_iter()
        .map(|s| {
            let ticked = draft.surfaces.contains(&s);
            let tip = match draft.compatible_surface(s) {
                Ok(()) => format!("Surface: {}", s.label()),
                Err(why) => format!("Surface: {}: {why}", s.label()),
            };
            (s.label().into(), Hit::SurfaceToggle(s), ticked, tip)
        })
        .collect();
    wrap_pills(c, x, y, width, &choices)
}

fn draw_machines_section(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, x: f32, y: f32, width: f32) -> f32 {
    let y = draw_section_label(c, "Only on (leave empty for every machine)", x, y, width);
    let mut names: Vec<String> = w.machines.owned().chain(w.machines.shared()).map(|m| m.name.clone()).collect();
    for extra in &draft.machines {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(extra)) {
            names.push(extra.clone());
        }
    }
    let choices: Vec<(String, Hit, bool, String)> = names
        .into_iter()
        .map(|name| {
            let active = draft.machines.iter().any(|m| m.eq_ignore_ascii_case(&name));
            (name.clone(), Hit::MachineToggle(name.clone()), active, format!("Only on: {name}"))
        })
        .collect();
    wrap_pills(c, x, y, width, &choices)
}

fn wrap_pills(c: &mut Canvas, x: f32, y: f32, width: f32, items: &[(String, Hit, bool, String)]) -> f32 {
    let (mut cx, mut cy) = (x, y);
    for (label, hit, active, tip) in items {
        let pw = pill_width(c, label);
        if cx > x && cx + pw > x + width {
            cx = x;
            cy += BUTTON + 5.0;
        }
        draw_pill(c, Rect::new(cx, cy, pw, BUTTON), label, hit.clone(), *active, tip);
        cx += pw + 5.0;
    }
    cy + BUTTON
}

fn panel_label(p: Panel) -> &'static str {
    match p {
        Panel::Changes => "Changes",
        Panel::Worktrees => "Worktrees",
        Panel::History => "History",
        Panel::Chat => "Chat",
        Panel::Agents => "Agents",
        Panel::Settings => "Settings",
        Panel::Folders => "Folders",
    }
}
