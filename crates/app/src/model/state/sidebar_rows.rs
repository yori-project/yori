//! The sidebar's rows as `state` says them: sessions, shared sessions,
//! machines, pins and the folder tree, and the state words of terminals
//! and sessions.

use super::super::machines::MachineView;
use super::super::presence::{DRAWN, others_in, owner_of};
use super::super::sidebar::{session_meta, shared_meta};
use super::super::workspace::Workspace;
use super::{UiFacts, agents, avatar_json, terminal};
use crate::model::machines::SessionView;
use serde_json::{Value, json};
use std::time::SystemTime;
use yori_client::TerminalState;

/// The sidebar (`sidebar`): how it is shown, and its rows. The UI adds
/// each drawn row's `rect`.
pub(super) fn sidebar_json(w: &Workspace, ui: &UiFacts) -> Value {
    let now = SystemTime::now();
    json!({
        "visible": w.sidebar_shown() != super::super::workspace::ShownSidebar::Rail,
        "rail": w.sidebar_shown() == super::super::workspace::ShownSidebar::Rail,
        "scroll": w.win().sidebar_scroll,
        // Where its rows (the rail's icons) start: under the logo, or
        // below macOS's window buttons.
        "rows_top": super::super::sidebar_top::rows_top(w),
        "machine": {"name": w.machines.local().name, "state": "local"},
        "machines": machines_json(w, now),
        // The note above the footer while direct paths are off.
        "note": super::super::sidebar_note::note(w),
        "sessions": sessions_json(w, ui),
        "shared": shared_json(w, ui, now),
        "agents": agents(w),
        "pins": pins(w),
        "files": files(w),
    })
}

/// The sessions under each machine of "Machines" (the provisional
/// contract in scenarios.md, "App people"), each with the pins it is under.
fn sessions_json(w: &Workspace, ui: &UiFacts) -> Vec<Value> {
    w.machines
        .owned()
        .flat_map(|m| {
            // The pins each is under, by id: empty, it's in
            // its machine's own list.
            let by_pin = w.session_pins(&m.id);
            m.sessions.iter().map(move |s| {
                let mut row = session_json(w, ui, m, s);
                let pins = by_pin.get(&s.id).cloned().unwrap_or_default();
                row["pins"] = json!(pins.iter().map(|p| p.to_string()).collect::<Vec<_>>());
                row
            })
        })
        .collect()
}

/// One session's row, as listed by machine `m`.
fn session_json(w: &Workspace, ui: &UiFacts, m: &MachineView, s: &SessionView) -> Value {
    let members = others_in(s, &m.id, w.machines.local_id());
    // Its row's look: its agent's mark and title.
    let look = super::super::sidebar::session_look(w, m, s);
    json!({
        "mark": look.agent.as_ref().map(|(id, _)| id.clone()),
        "more_agents": look.more,
        "subtitle": look.subtitle,
        "id": s.id.as_str(),
        "name": s.name,
        "machine": m.id.as_str(),
        "state": session_state(&s.terminals),
        "meta": session_meta(m, s),
        "dimmed": m.reach.dimmed(),
        "open": w.panes.values().any(|p| p.machine == m.id && p.session.as_ref() == Some(&s.id)),
        // Everyone else in it, in their colours, three then "+N".
        "members": members.iter().enumerate().map(|(i, a)| {
            let mut m = avatar_json(w, a, ui);
            m["drawn"] = json!(i < DRAWN);
            m
        }).collect::<Vec<_>>(),
        "more": members.len().saturating_sub(DRAWN),
        "terminals": s.terminals.iter().map(|t| terminal::sidebar_terminal(w, &m.id, t)).collect::<Vec<_>>(),
    })
}

/// The rows under "Shared with you": each session shared with this home,
/// with its machine's owner and what this home may do there.
fn shared_json(w: &Workspace, ui: &UiFacts, now: SystemTime) -> Vec<Value> {
    w.machines
        .shared()
        .flat_map(|m| {
            m.shared_sessions().into_iter().map(move |r| {
                let mut row = match m.sessions.iter().find(|s| s.id == r.session) {
                    Some(s) => session_json(w, ui, m, s),
                    None => json!({"id": r.session.as_str(), "name": r.name, "machine": m.id.as_str(),
                                   "state": "unknown", "dimmed": true, "open": false, "members": [], "more": 0,
                                   "terminals": []}),
                };
                // Its machine's owner, in their colour.
                let listed = m.sessions.iter().find(|s| s.id == r.session);
                row["owner"] = owner_of(&m.name, &m.id, listed).map(|a| avatar_json(w, &a, ui)).unwrap_or(Value::Null);
                row["machine_name"] = json!(m.name);
                row["label"] = json!(format!("{} · {}", m.name, r.name));
                row["role"] = json!(r.role.map(|r| format!("{r:?}").to_lowercase()));
                row["meta"] = json!(shared_meta(m, r.role, now));
                row
            })
        })
        .collect()
}

/// Every machine, as its row in "Machines" says it.
fn machines_json(w: &Workspace, now: SystemTime) -> Vec<Value> {
    let starred = w.machines.starred().id.clone();
    w.machines.list.iter().map(|m| machine_json(w, m, m.id == starred, now)).collect()
}

/// One machine's row.
fn machine_json(w: &Workspace, m: &MachineView, starred: bool, now: SystemTime) -> Value {
    json!({
        "id": m.id.as_str(),
        "name": m.name,
        "kind": match m.kind {
            super::super::machines::Kind::Local => "local",
            super::super::machines::Kind::Owner => "owner",
            super::super::machines::Kind::Shared(_) => "shared",
        },
        "state": m.reach.word(),
        "detail": m.detail(now),
        // Its row's tooltip, its path's words first.
        "tooltip": m.tooltip(w.machines.direct_paths),
        "meta": m.meta(now),
        // What its row says while hovered: an age in short.
        "meta_short": m.meta_short(now),
        // What its row says: "This machine" for this one.
        "label": m.label(),
        "this": m.kind == super::super::machines::Kind::Local,
        "starred": starred,
        "collapsed": w.machines.is_collapsed(&m.id),
        "addresses": m.addresses,
        // Its SSH address, and the port, if any.
        "ssh": m.ssh.as_ref().map(|s| s.address.clone()),
        "ssh_port": m.ssh.as_ref().and_then(|s| s.port),
        "sessions": m.sessions.len(),
        // What its row under it says it keeps unseen; null: nothing.
        "kept_unseen": super::super::machines::KeptUnseen::of(m).words(),
        "folders": w.folders_shown(&m.id),
        // The count beside its row's worktrees icon; null: no icon.
        "worktrees": w.worktrees_count(&m.id),
        // Its tree shows hidden entries (the eye on its row).
        "hidden_shown": w.files.trees.get(&m.id).is_some_and(|t| t.hidden),
        // The catalog programs found there, by id: null
        // until its first look is back.
        "installed": w.installs.of(&m.id).map(|i| w.catalog.entries().iter().filter(|e| i.has(e)).map(|e| e.id.clone()).collect::<Vec<_>>()),
    })
}

/// Every pin of every machine this home owns, as
/// drawn (its daemon's, this app's edits over them): its machine (`id`)
/// and name, its folder's name and path, its group's name, how many tabs
/// are open in it, whether its daemon has kept it (`kept`: until then its
/// quick actions wait), whether it's missing, and whether its files are
/// shown (`open`). The UI adds `rect` while it is drawn.
fn pins(w: &Workspace) -> Vec<Value> {
    use super::super::files::{all_pins, pin_name};
    let mut out = Vec::new();
    for m in w.machines.owned() {
        let shown = w.shown_pins(&m.id);
        let by_pin = w.session_pins(&m.id);
        for (p, group) in all_pins(&shown) {
            let mut under: Vec<&str> =
                by_pin.iter().filter(|(_, pins)| pins.contains(&p.id)).map(|(s, _)| s.as_str()).collect();
            under.sort_unstable();
            out.push(json!({
                "id": p.id.to_string(),
                "machine": m.id.as_str(),
                "machine_name": m.name,
                "folder": pin_name(&p.folder),
                "path": p.folder.display().to_string(),
                "group": group.map(|g| g.name.clone()),
                "group_id": group.map(|g| g.id.to_string()),
                "tabs": w.tabs_in(&m.id, &p.folder),
                // The sessions drawn under it.
                "sessions": under,
                "kept": w.kept_pin_folder(&m.id, p.id).is_ok(),
                "missing": w.files.missing.contains(&(m.id.clone(), p.folder.clone())),
                "open": w.files.trees.get(&m.id).is_some_and(|t| t.is_open(p.id)),
                "rect": null,
            }));
        }
    }
    out
}

/// The trees' rows as the sidebar lists them: every machine whose
/// folders are shown, each entry (home's at depth 1: there is no "~ (all
/// folders)" row), with its path from home, kind and depth; and each
/// open pin's, with the pin's `id` as `pin` (null in the folder tree) and
/// absolute paths. The UI adds `rect` while it is drawn.
fn files(w: &Workspace) -> Vec<Value> {
    use super::super::sidebar::Row;
    let (rows, _) = super::super::sidebar::rows(w);
    let pin_id = |pin: &Option<yori_client::PinId>| pin.map(|p| p.to_string());
    rows.iter()
        .filter_map(|p| match &p.row {
            Row::Entry { machine, pin, path, name, folder, expanded, depth } => Some(json!({
                "machine": machine.as_str(), "pin": pin_id(pin), "path": path, "name": name,
                "kind": if *folder { "folder" } else { "file" }, "depth": depth + 1, "expanded": expanded,
                "rect": null,
            })),
            Row::EntryMore { machine, pin, folder, hidden, depth } => Some(json!({
                "machine": machine.as_str(), "pin": pin_id(pin), "path": folder, "kind": "more", "more": hidden,
                "depth": depth + 1, "rect": null,
            })),
            Row::EntryNote { machine, pin, folder, text, depth } => Some(json!({
                "machine": machine.as_str(), "pin": pin_id(pin), "path": folder, "kind": "note", "note": text,
                "depth": depth + 1, "rect": null,
            })),
            _ => None,
        })
        .collect()
}

/// A terminal's state as the sidebar says it.
pub fn terminal_state(state: &TerminalState) -> &'static str {
    match state {
        TerminalState::Running => "running",
        TerminalState::Exited { .. } => "exited",
        TerminalState::Unreachable => "unreachable",
        TerminalState::Lost => "lost",
        TerminalState::LostKept => "lost (kept)",
    }
}

/// A session's state dot: the most telling of its terminals'.
pub fn session_state(terminals: &[yori_client::Terminal]) -> &'static str {
    let states: Vec<TerminalState> = terminals.iter().map(|t| t.state.clone()).collect();
    if states.contains(&TerminalState::Unreachable) {
        "unreachable"
    } else if states.contains(&TerminalState::Running) {
        "running"
    } else if states.iter().any(|s| matches!(s, TerminalState::Exited { .. })) {
        "exited"
    } else if states.contains(&TerminalState::Lost) {
        "lost"
    } else if states.contains(&TerminalState::LostKept) {
        // It comes back as a shell when the daemon next starts.
        "lost (kept)"
    } else {
        "running"
    }
}
