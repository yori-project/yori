//! The quick actions as `state` says them: the person's own, what each
//! surface shows, and any open `···` overflow popover.

use super::super::quick_actions::{Action, Surface};
use super::super::workspace::Workspace;
use super::super::workspace::quick_actions::MoreRow;
use serde_json::{Map, Value, json};

pub(super) fn quick_actions_json(w: &Workspace) -> Value {
    let read = &w.quick_actions.file;
    let placed = |s: Surface| read.surfaces.list(s).iter().map(|p| p.word()).collect::<Vec<_>>();
    let surfaces: Map<String, Value> =
        Surface::ALL.into_iter().map(|s| (s.key().to_string(), json!(placed(s)))).collect();
    let more = w.win().quick_more.as_ref().map(|menu| {
        let rows = w.more_menu_rows(&menu.row);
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
        json!({
            "surface": menu.row.surface().key(),
            "items": items,
            "selected": selected,
        })
    });
    json!({
        "items": read.actions.iter().map(action_json).collect::<Vec<_>>(),
        "surfaces": surfaces,
        "show_detected_agents": read.surfaces.show_detected_agents,
        "icons": w.quick_actions.icons.iter().map(|i| &i.file).collect::<Vec<_>>(),
        "more": more,
    })
}

fn action_json(action: &Action) -> Value {
    json!({"id": action.handle, "label": action.definition.label, "kind": action.definition.does.kind()})
}
