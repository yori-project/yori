//! Settings' Snippets section as `state` says it: the snippets, how the
//! last change to their file went, the row the keys are on, and the form.

use super::super::snippets::{Draft, Field, Targeting};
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
    let items = snippets.list.iter().map(|s| {
        let item = json!({"id": s.handle, "name": s.name, "command": s.command});
        with_targeting(item, &s.targeting)
    });
    json!({
        "items": items.collect::<Vec<_>>(),
        "status": status,
        "saving": snippets.is_writing(),
        "selected": snippets.row,
        "form": snippets.draft.as_ref().map(|draft| form_json(w, draft)),
    })
}

/// The form: what it changes or started from, what is typed and chosen,
/// what has the keys, and why it couldn't be saved.
fn form_json(w: &Workspace, draft: &Draft) -> Value {
    let editor = |field| &draft.input(field).editor;
    let focused = draft.field().map(editor);
    let form = json!({
        "editing": draft.editing().map(|s| &s.handle),
        "from": draft.pane().map(|p| p.to_string()),
        "name": editor(Field::Name).text(),
        "command": editor(Field::Command).text(),
        "field": draft.control().as_str(),
        "selection": focused.and_then(|e| e.selection_text()),
        "changed": draft.is_changed(),
        "marked": focused.and_then(|e| e.marked.as_ref()),
        "error": draft.error.as_ref().map(|why| shown(w, why)),
    });
    with_targeting(form, draft.targeting())
}

/// `of` with where it runs: null, null and false for the focused pane.
fn with_targeting(mut of: Value, targeting: &Targeting) -> Value {
    of["machine"] = json!(targeting.machine());
    of["target"] = json!(targeting.target().name());
    of["new_tab"] = json!(targeting.new_tab());
    of
}

/// `said` in the language shown.
fn shown(w: &Workspace, said: &Said) -> String {
    w.languages.show(said).text().to_string()
}
