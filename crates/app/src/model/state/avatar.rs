//! One person as `state` says them, wherever they are drawn.

use super::super::workspace::Workspace;
use super::UiFacts;
use serde_json::{Value, json};

/// One person as `state` says them: `name`, `initial` (as
/// drawn: one letter or two), `colour` and `dulled` (hex), `palette` (the
/// `[members]` entry), `looking`, `you`, `role`, `fingerprint` (16 hex
/// digits, or null) and `tooltip`.
pub(super) fn avatar_json(w: &Workspace, a: &super::super::presence::Avatar, ui: &UiFacts) -> Value {
    let c = ui.members[a.colour.min(super::super::presence::COLOURS - 1)];
    json!({
        "name": w.languages.show(&super::super::presence::called(&a.name)).text(),
        "initial": a.initials,
        "colour": c.colour.to_hex(),
        "dulled": c.dulled.to_hex(),
        "palette": a.colour,
        "looking": a.looking,
        "you": a.you,
        "role": format!("{:?}", a.role).to_lowercase(),
        "fingerprint": a.key.map(|k| k.to_string().replace(' ', "")),
        "tooltip": w.languages.show(&a.tooltip()).text(),
    })
}
