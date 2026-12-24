//! Settings' Snippets section as `state` says it: the snippets, how the
//! last change to their file went, the row the keys are on, and the form.

use super::super::snippets::{Draft, Field};
use super::super::workspace::Workspace;
use serde_json::{Value, json};

/// The snippets, whether Settings shows them or not.
pub(super) fn snippets_json(w: &Workspace) -> Value {
    let snippets = &w.snippets;
    let items = snippets.list.iter().map(|s| json!({"id": s.handle, "name": s.name, "command": s.command}));
    json!({
        "items": items.collect::<Vec<_>>(),
        "status": snippets.status(),
        "saving": snippets.is_writing(),
        "selected": snippets.row,
        "form": snippets.draft.as_ref().map(form_json),
    })
}

/// The form: what it changes or started from, what is typed, the field
/// that has the keys, and why it couldn't be saved.
fn form_json(draft: &Draft) -> Value {
    let editor = |field| &draft.input(field).editor;
    json!({
        "editing": draft.editing().map(|s| &s.handle),
        "from": draft.pane().map(|p| p.to_string()),
        "name": editor(Field::Name).text(),
        "command": editor(Field::Command).text(),
        "field": draft.field.as_str(),
        "selection": editor(draft.field).selection_text(),
        "changed": draft.is_changed(),
        "marked": editor(draft.field).marked,
        "error": draft.error,
    })
}
