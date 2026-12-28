//! The tab strip as `state` says it: every tab, and the groups they are drawn in.

use super::super::layout::{PaneId, Tab, TabId};
use super::super::workspace::{Group, Workspace};
use serde_json::{Value, json};

/// Every tab, of every window, in strip order (`tabs[]`).
pub(super) fn tabs_json(w: &Workspace, groups: &[Group]) -> Vec<Value> {
    let active = w.layout.active().map(|t| t.id);
    w.layout.tabs().iter().map(|t| tab_json(w, t, groups.iter().find(|g| g.tabs.contains(&t.id)), active)).collect()
}

/// One tab: `group` is the strip's group it is in, `active` the tab shown.
fn tab_json(w: &Workspace, t: &Tab, group: Option<&Group>, active: Option<TabId>) -> Value {
    let terminal = w.viewer_host(t.stored_focus()).map_or(t.stored_focus(), |(p, _)| p);
    let focus = w.panes.get(&terminal);
    json!({
        "id": t.id.to_string(),
        // The window holding it.
        "window": w.layout.window_of(t.id).map(|x| x.to_string()),
        "kind": tab_kind(w, terminal),
        "title": w.languages.show(&w.tab_title(t.id)).text(),
        "session": focus.and_then(|p| p.session.as_ref()).map(|s| s.as_str().to_string()),
        "group": group.filter(|g| !g.starting).and_then(|g| tab_group_json(w, g)),
        "dimmed": group.is_some_and(|g| g.dimmed),
        "dulled": group.is_some_and(|g| g.dulled),
        "structure": w.tab_key(t.id).map(|k| k.to_string()),
        "state": focus.map(|p| p.status.as_str()).unwrap_or("running"),
        "shown": Some(t.id) == active,
        // Someone asks to drive a pane of it, not shown.
        "asker": w.tab_asker(t.id).map(|a| w.languages.show(&super::super::presence::called(&a.name)).text().to_string()),
        // The bell mark.
        "bell": w.tab_bell(t.id),
        // The echo mark.
        "echo": w.tab_echo(t.id),
        "focus": t.stored_focus().to_string(),
        "panes": t.root.panes().iter().map(|p| p.to_string()).collect::<Vec<_>>(),
    })
}

/// What a tab whose focused pane is `focus` shows, in the order a view is
/// looked for: one of the app's own views, else terminals.
fn tab_kind(w: &Workspace, focus: PaneId) -> &'static str {
    let views: [(bool, &'static str); 6] = [
        (w.settings_tab == Some(focus), "settings"),
        (w.is_agents_view(focus), "agents"),
        (w.viewers.contains_key(&focus), "viewer"),
        (w.changes.contains_key(&focus), "changes"),
        (w.history.contains_key(&focus), "history"),
        (w.worktrees.views.contains_key(&focus), "worktrees"),
    ];
    views.into_iter().find(|(shows, _)| *shows).map_or("terminals", |(_, kind)| kind)
}

/// A tab's group as `tabs[].group` says it: its session and machine, or
/// only its machine for viewer tabs in no session's group.
fn tab_group_json(w: &Workspace, g: &Group) -> Option<Value> {
    match (&g.place, &g.files) {
        (Some(p), _) => Some(json!({
            "session": p.session.as_str(),
            "machine": p.machine.as_str(),
            "label": label(w, g),
        })),
        // Viewer tabs in no session's group: "files · build".
        (None, Some(m)) => Some(json!({"session": null, "machine": m.as_str(), "label": label(w, g)})),
        _ => None,
    }
}

/// `g`'s label as drawn; empty for this window's own tabs, which have none.
fn label(w: &Workspace, g: &Group) -> String {
    g.label.as_ref().map(|label| w.languages.show(label).text().to_string()).unwrap_or_default()
}

/// The strip's groups (each tab's, by its session and machine, with the
/// label as drawn) and how far it is scrolled.
pub(super) fn strip_json(w: &Workspace, groups: &[Group]) -> Value {
    json!({
        "groups": groups.iter().map(|g| json!({
            "label": label(w, g),
            "session": g.place.as_ref().filter(|_| !g.starting).map(|p| p.session.as_str().to_string()),
            "machine": g.place.as_ref().map(|p| p.machine.as_str().to_string()).or_else(|| g.files.as_ref().map(|m| m.as_str().to_string())),
            "tabs": g.tabs.iter().map(|t| t.to_string()).collect::<Vec<_>>(),
            "dimmed": g.dimmed,
            "dulled": g.dulled,
        })).collect::<Vec<_>>(),
        "scroll": w.win().strip_scroll,
    })
}
