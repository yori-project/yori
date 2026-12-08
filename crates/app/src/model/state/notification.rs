//! One notification as `state` says it.

use serde_json::{Value, json};

/// One notification as `state` says it: `id`, `machine`,
/// `terminal`, `kind` (`"needs_you"`, `"finished"`, `"bell_needs_you"`: a
/// title-read agent's bell; `"program"`: `OSC 9` or `OSC 777`), `title`, `body`,
/// `desktop_id` (the desktop's own id for it, once it gave one).
pub(super) fn note(n: &super::super::workspace::Note) -> Value {
    json!({
        "id": n.id,
        "machine": n.machine.as_str(),
        "terminal": match &n.about { super::super::workspace::NoteAbout::Terminal(t) => Some(t.as_str()), super::super::workspace::NoteAbout::Chat(_) => None },
        "session": match &n.about { super::super::workspace::NoteAbout::Chat(s) => Some(s.as_str()), super::super::workspace::NoteAbout::Terminal(_) => None },
        "kind": n.kind.as_str(),
        "title": n.title,
        "body": n.body,
        "desktop_id": n.desktop,
    })
}
