//! Where each row a test clicks was drawn, found from the frame's click
//! areas: the sidebar's sessions and terminals, machines, agents, pins and
//! folder entries, the Agents view's rows, and Jump anywhere's items.

use super::super::scene::{Scene, Target};
use crate::model::files::InTree;
use crate::model::layout::Rect;
use serde_json::{Value, json};

/// A rect as `state` says it.
pub(super) fn rect(r: &Rect) -> Value {
    json!({"x": r.x, "y": r.y, "width": r.w, "height": r.h})
}

/// Give every row of `s` that a click area of `scene` draws the rect it
/// was drawn in.
pub(super) fn add_hit_rects(s: &mut Value, scene: &Scene) {
    for hit in &scene.hits {
        let at = rect(&super::target_rect(scene, hit));
        match &hit.target {
            Target::SessionTerminal { machine, session, terminal } => {
                terminal_rect(s, (machine.as_str(), session.as_str(), terminal.as_str()), at);
            }
            Target::Session { machine, session } | Target::Shared { machine, session } => {
                let list = if matches!(hit.target, Target::Shared { .. }) { "shared" } else { "sessions" };
                let found = row_of(&mut s["sidebar"][list], |r| {
                    r["id"] == json!(session.as_str()) && r["machine"] == json!(machine.as_str())
                });
                set(found, "rect", at);
            }
            Target::Machine(id) | Target::RailMachine(id) => {
                let key = if matches!(hit.target, Target::Machine(_)) { "rect" } else { "rail_rect" };
                set(row_of(&mut s["sidebar"]["machines"], |r| r["id"] == json!(id.as_str())), key, at);
            }
            Target::Agent { machine, terminal, .. } => {
                let found = row_of(&mut s["sidebar"]["agents"], |r| {
                    r["terminal"] == json!(terminal.as_str()) && r["machine"] == json!(machine.as_str())
                });
                set(found, "rect", at);
            }
            Target::AgentsRow { machine, terminal, .. } | Target::AgentsButton { machine, terminal, .. } => {
                let key = if matches!(hit.target, Target::AgentsRow { .. }) { "rect" } else { "button_rect" };
                agents_view_rect(s, (machine.as_str(), terminal.as_str()), key, at);
            }
            Target::JumpItem(i, _) => {
                set(s["jump"]["items"].as_array_mut().and_then(|items| items.get_mut(*i)), "rect", at);
            }
            Target::Pin { machine, pin } => {
                let found = row_of(&mut s["sidebar"]["pins"], |r| {
                    r["id"] == json!(pin.to_string()) && r["machine"] == json!(machine.as_str())
                });
                set(found, "rect", at);
            }
            Target::Entry { at: entry, .. } => entry_rect(s, entry, at),
            _ => {}
        }
    }
}

/// The rect of the files row `entry` names, in its tree ("N more" rows
/// share their folder's path, and aren't it).
fn entry_rect(s: &mut Value, entry: &InTree, at: Value) {
    let pin = entry.pin.map(|p| p.to_string());
    let found = row_of(&mut s["sidebar"]["files"], |r| {
        r["machine"] == json!(entry.machine.as_str())
            && r["pin"] == json!(pin)
            && r["path"] == json!(entry.path)
            && r["kind"] != "more"
    });
    set(found, "rect", at);
}

/// The first row of the list `list` that `matches`.
fn row_of(list: &mut Value, matches: impl Fn(&Value) -> bool) -> Option<&mut Value> {
    list.as_array_mut()?.iter_mut().find(|r| matches(r))
}

/// `row[key] = at`, where there is a row.
fn set(row: Option<&mut Value>, key: &str, at: Value) {
    if let Some(r) = row {
        r[key] = at;
    }
}

/// A terminal's row: its own rect, and its session's the first of its
/// rows.
fn terminal_rect(s: &mut Value, (machine, session, terminal): (&str, &str, &str), at: Value) {
    let Some(r) =
        row_of(&mut s["sidebar"]["sessions"], |r| r["id"] == json!(session) && r["machine"] == json!(machine))
    else {
        return;
    };
    if !r["rect"].is_object() {
        r["rect"] = at.clone();
    }
    set(row_of(&mut r["terminals"], |t| t["id"] == json!(terminal)), "rect", at);
}

/// The Agents view's rows and their buttons.
fn agents_view_rect(s: &mut Value, (machine, terminal): (&str, &str), key: &str, at: Value) {
    let rows = s["agents_view"]["groups"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .flat_map(|g| g["rows"].as_array_mut().into_iter().flatten());
    for r in rows {
        if r["terminal"] == json!(terminal) && r["machine"] == json!(machine) {
            r[key] = at.clone();
        }
    }
}
