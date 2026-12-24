//! The quick actions as `state` says them: the person's own, and what each
//! surface shows.

use super::super::quick_actions::{Action, Surface};
use super::super::workspace::Workspace;
use serde_json::{Map, Value, json};

pub(super) fn quick_actions_json(w: &Workspace) -> Value {
    let read = &w.quick_actions.file;
    let placed = |s: Surface| read.surfaces.list(s).iter().map(|p| p.word()).collect::<Vec<_>>();
    let surfaces: Map<String, Value> =
        Surface::ALL.into_iter().map(|s| (s.key().to_string(), json!(placed(s)))).collect();
    json!({
        "items": read.actions.iter().map(action_json).collect::<Vec<_>>(),
        "surfaces": surfaces,
        "show_detected_agents": read.surfaces.show_detected_agents,
        "icons": w.quick_actions.icons.iter().map(|i| &i.file).collect::<Vec<_>>(),
    })
}

fn action_json(action: &Action) -> Value {
    json!({"id": action.handle, "label": action.definition.label, "kind": action.definition.does.kind()})
}
