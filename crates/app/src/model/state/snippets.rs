//! Settings' Snippets section as `state` says it: the snippets, how the
//! last change to their file went, the row the keys are on, and the form.

use super::super::snippets::{Draft, Field};
use super::super::workspace::Workspace;
use crate::language::Said;
use crate::language::messages::settings;
use serde_json::{Value, json};

/// The snippets, whether Settings shows them or not.
pub(super) fn snippets_json(w: &Workspace) -> Value {
    let snippets = &w.snippets;
    let status = snippets.said.as_ref().map(|said| match said {
        Ok(()) => "saved".to_string(),
        Err(why) => shown(w, &settings::not_saved(why.clone()).into()),
    });
    let items = snippets.list.iter().map(|s| json!({"id": s.handle, "name": s.name, "command": s.command}));
    json!({
        "items": items.collect::<Vec<_>>(),
        "status": status,
        "saving": snippets.is_writing(),
        "selected": snippets.row,
        "form": snippets.draft.as_ref().map(|draft| form_json(w, draft)),
    })
}

/// The form: what it changes or started from, what is typed, the field
/// that has the keys, and why it couldn't be saved.
fn form_json(w: &Workspace, draft: &Draft) -> Value {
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
        "error": draft.error.as_ref().map(|why| shown(w, why)),
    })
}

/// `said` in the language shown.
fn shown(w: &Workspace, said: &Said) -> String {
    w.languages.show(said).text().to_string()
}
