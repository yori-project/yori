//! The quick actions as `state` says them: the person's own, what each
//! surface shows, resolved pane bar buttons, any open `···`/`⚡` popover, and
//! Settings → Quick actions' active surface, preview, and form state.

use super::super::quick_actions::{Action, ChosenIcon, InPane, Machines, RowAt, Surface};
use super::super::workspace::Workspace;
use super::super::workspace::quick_actions::{MoreRow, Note, PressedAt};
use serde_json::{Map, Value, json};

pub(super) fn quick_actions_json(w: &Workspace) -> Value {
    let read = &w.quick_actions.file;
    let placed = |s: Surface| read.surfaces.list(s).iter().map(|p| p.word()).collect::<Vec<_>>();
    let surfaces: Map<String, Value> =
        Surface::ALL.into_iter().map(|s| (s.key().to_string(), json!(placed(s)))).collect();
    let button_json = |b: crate::model::workspace::quick_actions::QuickButton| {
        json!({
            "id": b.placed.word(),
            "name": b.name,
            "tip": w.languages.show(&b.tip).text(),
            "lit": b.lit,
            "dimmed": b.dimmed.map(|d| d.why),
        })
    };
    let top_bar: Vec<Value> =
        w.quick_buttons(Surface::TopBar, &PressedAt::TopBar).into_iter().map(button_json).collect();
    let pane_bar: Vec<Value> = w
        .layout
        .focused()
        .filter(|pane| w.panes.contains_key(pane))
        .map(|pane| w.quick_buttons(Surface::PaneBar, &PressedAt::PaneBar(pane)).into_iter().map(button_json).collect())
        .unwrap_or_default();
    let shown = w.quick_actions_with_draft();
    let preview: Vec<Value> = w
        .quick_preview(&shown, w.quick_actions.surface)
        .into_iter()
        .map(|(p, item)| json!({"id": p.word(), "name": item.name, "kind": w.quick_kind_word(&shown, &p)}))
        .collect();
    json!({
        "items": read.actions.iter().map(action_json).collect::<Vec<_>>(),
        "surfaces": surfaces,
        "surface": w.quick_actions.surface.key(),
        "preview": preview,
        "top_bar": top_bar,
        "pane_bar": pane_bar,
        "show_detected_agents": read.surfaces.show_detected_agents,
        "icons": w.quick_actions.icons.iter().map(|i| &i.file).collect::<Vec<_>>(),
        "more": more_json(w),
        "group": group_json(w),
        "form": form_json(w),
        "rows": w.quick_rows().iter().map(|row| row_json(w, row)).collect::<Vec<_>>(),
        "selected": w.quick_actions.selected.as_ref().map(|row| row_json(w, row)),
        "menu": w.quick_actions.menu.as_ref()
            .map(|_| w.quick_row_menu_items().into_iter().map(|i| i.words).collect::<Vec<_>>()),
        "said": w.quick_actions.said.as_ref().map(|note| match note {
            Note::Done(words) | Note::Refused(words) => words,
        }),
        "can_undo": w.quick_actions.can_undo(),
        "status": w.quick_actions.status(),
    })
}

/// An entry of the surface Settings shows, in its open groups too.
fn row_json(w: &Workspace, row: &RowAt) -> Value {
    let file = &w.quick_actions.file;
    json!({
        "id": row.placed.word(),
        "name": w.quick_item(file, &row.placed).name,
        "group": row.parent.as_ref().map(|g| file.place_name(w.quick_actions.surface, Some(g))),
    })
}

fn group_json(w: &Workspace) -> Option<Value> {
    let menu = w.win().quick_group.as_ref()?;
    let rows = w.group_buttons(&menu.id, &menu.at);
    let selected = w.group_menu_selected_index(&rows);
    let items: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(i, b)| {
            json!({
                "id": b.placed.word(),
                "name": b.name,
                "dimmed": b.dimmed.as_ref().map(|d| &d.why),
                "selected": selected == Some(i),
            })
        })
        .collect();
    Some(json!({
        "id": menu.id,
        "pinned": menu.pinned,
        "items": items,
        "selected": selected,
    }))
}

fn more_json(w: &Workspace) -> Option<Value> {
    let menu = w.win().quick_more.as_ref()?;
    let rows = w.more_menu_rows(&menu.from);
    let selected = w.more_menu_selected_index(&rows);
    let items: Vec<Value> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, row)| match row {
            MoreRow::Action(b) => Some(json!({
                "name": b.name,
                "dimmed": b.dimmed.as_ref().map(|d| &d.why),
                "selected": selected == Some(i),
            })),
            MoreRow::Customise(_) => None,
        })
        .collect();
    Some(json!({
        "surface": menu.from.surface().key(),
        "items": items,
        "selected": selected,
    }))
}

fn form_json(w: &Workspace) -> Option<Value> {
    let draft = w.quick_actions.draft.as_ref()?;
    let icon = draft.look().map(|(icon, _)| match icon {
        ChosenIcon::Glyph(g) => g.word().to_string(),
        ChosenIcon::File(f) => f.clone(),
    });
    Some(json!({
        "editing": draft.editing().map(|a| &a.handle),
        "new": draft.is_new(),
        "label": draft.label.editor.text(),
        "kind": draft.does.kind(),
        "target": draft.target(),
        "items": draft.does.items().iter().map(|p| p.word()).collect::<Vec<_>>(),
        "in_pane": draft.in_pane().map(InPane::key),
        "icon": icon,
        "tint": draft.look().map(|(_, tint)| tint.word()),
        "machines": match &draft.machines {
            Machines::Every => &[][..],
            Machines::Only(names) => names,
        },
        "error": draft.error,
    }))
}

fn action_json(action: &Action) -> Value {
    json!({"id": action.handle, "label": action.definition.label, "kind": action.definition.does.kind()})
}
