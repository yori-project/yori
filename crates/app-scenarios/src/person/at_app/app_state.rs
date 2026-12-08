//! Reading the app's `state`: its sidebar, panes, tabs, sessions, terminals,
//! machines and pins, as the steps and expectations look them up.

use anyhow::{Result, anyhow};
use serde_json::Value;
use yori_scenario::Terminal;

/// Whether the sidebar's last frame draws every row the app lists: each
/// machine of "Machines", each session of one not collapsed, and each
/// row under "Shared with you", has a rectangle. A machine that only
/// shares with you (`kind` "shared") is listed but has no row of its own
/// (its sessions are drawn under "Shared with you"), so it never has one.
/// The rows are what the app knows now, their rectangles where its last
/// frame drew them, and a click lands on what is drawn when it comes: a
/// row listed but not drawn yet moves the rows below it once it is (the
/// next frame, later on a busy machine). Hidden, or the rail, it has no rows.
pub(super) fn sidebar_drawn(s: &Value) -> bool {
    let sidebar = &s["sidebar"];
    if sidebar["visible"] != true || sidebar["rail"] == true {
        return true;
    }
    let machines = sidebar["machines"].as_array().map(Vec::as_slice).unwrap_or_default();
    let open = |id: &Value| machines.iter().any(|m| m["id"] == *id && m["collapsed"] == false);
    let rows = |key: &str| sidebar[key].as_array().map(Vec::as_slice).unwrap_or_default();
    machines.iter().all(|m| m["kind"] == "shared" || m["rect"].is_object())
        && rows("sessions").iter().all(|r| !open(&r["machine"]) || r["rect"].is_object())
        && rows("shared").iter().all(|r| r["rect"].is_object())
}

/// Whether the state has `field` at all, by its key, whatever its value
/// (null and empty count: the contract says these fields are always
/// there): `sidebar.machines`, or `tabs[].group` (the list is there, and
/// empty or its items have a `group`).
pub(super) fn has_field(s: &Value, field: &str) -> bool {
    let (part, rest) = field.split_once('.').map_or((field, None), |(p, r)| (p, Some(r)));
    match (part.strip_suffix("[]"), rest) {
        (Some(list), Some(rest)) => s
            .get(list)
            .and_then(Value::as_array)
            .is_some_and(|items| items.is_empty() || items.iter().any(|i| has_field(i, rest))),
        (Some(list), None) => s.get(list).is_some_and(Value::is_array),
        (None, Some(rest)) => s.get(part).is_some_and(|v| has_field(v, rest)),
        (None, None) => s.as_object().is_some_and(|o| o.contains_key(part)),
    }
}

/// The terminals open in the app: every pane of a terminals tab.
pub(super) fn terminals_open(s: &Value) -> usize {
    s["tabs"]
        .as_array()
        .map(|tabs| {
            tabs.iter().filter(|t| t["kind"] == "terminals").map(|t| t["panes"].as_array().map_or(0, Vec::len)).sum()
        })
        .unwrap_or(0)
}

/// Every pane, in every tab.
pub(super) fn panes(s: &Value) -> Vec<&Value> {
    s["panes"].as_array().map(|a| a.iter().collect()).unwrap_or_default()
}

/// The tabs of the strip's group labelled `label`, as [`Person::sees_tabs`]
/// writes them: `[api/1, api/2] [api/3]`.
pub(super) fn tabs_of_group(s: &Value, label: &str) -> String {
    let tabs = s["tabs"].as_array().map(|a| a.iter().collect::<Vec<_>>()).unwrap_or_default();
    let shown: Vec<String> = tabs
        .iter()
        .filter(|t| t["group"]["label"] == label)
        .map(|t| {
            let names: Vec<String> = t["panes"]
                .as_array()
                .map(|a| a.iter().collect::<Vec<_>>())
                .unwrap_or_default()
                .iter()
                .map(|id| match panes(s).into_iter().find(|p| p["id"] == **id) {
                    Some(p) => {
                        format!("{}/{}", p["session_name"].as_str().unwrap_or("?"), p["name"].as_str().unwrap_or("?"))
                    }
                    None => "?".into(),
                })
                .collect();
            format!("[{}]", names.join(", "))
        })
        .collect();
    shown.join(" ")
}

/// Every session row of the sidebar: under each machine of "Machines",
/// then under "Shared with you".
fn session_rows(s: &Value) -> impl Iterator<Item = &Value> {
    let list = |key: &str| s["sidebar"][key].as_array().map(|a| a.iter()).into_iter().flatten();
    list("sessions").chain(list("shared"))
}

/// The sidebar's row for `t`'s session: by its name, on `t`'s machine (its
/// row's `id`).
pub(super) fn session_row<'a>(s: &'a Value, t: &Terminal) -> Option<&'a Value> {
    let machine = machine_row(s, t.machine())?["id"].clone();
    session_rows(s).find(|r| r["name"] == t.session() && r["machine"] == machine)
}

/// The sessions the sidebar lists, for a failure.
pub(super) fn sessions(s: &Value) -> String {
    let names: Vec<&str> = session_rows(s).filter_map(|r| r["name"].as_str()).collect();
    if names.is_empty() { "none".into() } else { names.join(", ") }
}

/// The app's id of terminal `t`: its session's row, then the terminal of
/// that name (`pair/1` is session `pair`'s terminal `1`).
pub(super) fn terminal_id(s: &Value, t: &Terminal) -> Option<String> {
    let name = t.address().rsplit_once('/').map(|(_, n)| n)?;
    let row = session_row(s, t)?;
    let found = row["terminals"].as_array()?.iter().find(|x| x["name"] == name)?;
    found["id"].as_str().map(str::to_string)
}

/// The name in its session of the terminal the app calls `id`.
pub(super) fn terminal_name(s: &Value, id: &str) -> Option<String> {
    session_rows(s).find_map(|row| {
        let t = row["terminals"].as_array()?.iter().find(|x| x["id"] == id)?;
        t["name"].as_str().map(str::to_string)
    })
}

/// Where to press on `pane`'s bar to drag it (its title), and a point
/// over the strip past its last tab.
pub(super) fn bar_and_strip_end(s: &Value, pane: &Value) -> Result<((f64, f64), (f64, f64))> {
    let rect = |r: &Value| -> Option<(f64, f64, f64, f64)> {
        Some((r["x"].as_f64()?, r["y"].as_f64()?, r["width"].as_f64()?, r["height"].as_f64()?))
    };
    let p = rect(&pane["rect"]).ok_or_else(|| anyhow!("the pane has no rectangle: {pane}"))?;
    let strip = rect(&s["strip"]["rect"]).ok_or_else(|| anyhow!("the strip has no rectangle: {}", s["strip"]))?;
    let tabs = s["tabs"].as_array().cloned().unwrap_or_default();
    let last = tabs.iter().filter_map(|t| rect(&t["rect"])).fold(strip.0, |m, t| m.max(t.0 + t.2));
    Ok(((p.0 + 40.0, p.1 + 12.0), ((last + 30.0).min(strip.0 + strip.2 - 4.0), strip.1 + strip.3 / 2.0)))
}

/// The pane that shows `t`: the shown one, if more than one does. By the
/// terminal's id from its session's row; once that row has gone (a
/// session no longer shared), by its machine and the names its pane keeps.
pub(in crate::person) fn pane_of<'a>(s: &'a Value, t: &Terminal) -> Option<&'a Value> {
    let all: Vec<&Value> = match terminal_id(s, t) {
        Some(id) => panes(s).into_iter().filter(|p| p["terminal"] == id.as_str()).collect(),
        None => {
            let name = t.address().rsplit_once('/').map(|(_, n)| n)?;
            let named = |p: &&Value| p["session_name"] == t.session() && p["name"] == name;
            match machine_row(s, t.machine()) {
                Some(row) => {
                    let machine = row["id"].clone();
                    panes(s).into_iter().filter(|p| p["machine"] == machine).filter(named).collect()
                }
                // Its machine was forgotten: its panes stay,
                // on a machine the sidebar no longer lists.
                None => {
                    let listed = |id: &Value| {
                        s["sidebar"]["machines"].as_array().is_some_and(|m| m.iter().any(|m| m["id"] == *id))
                    };
                    panes(s).into_iter().filter(|p| !listed(&p["machine"])).filter(named).collect()
                }
            }
        }
    };
    all.iter().find(|p| p["shown"] == true).or(all.first()).copied()
}

/// The sidebar's row for machine `name`.
pub(super) fn machine_row<'a>(s: &'a Value, name: &str) -> Option<&'a Value> {
    s["sidebar"]["machines"].as_array()?.iter().find(|m| m["name"] == name)
}

/// The sidebar's pin of `folder` (its name) on machine `name`
/// (`sidebar.pins[].machine` is the machine's row's `id`).
pub(super) fn pin_row<'a>(s: &'a Value, machine: &str, folder: &str) -> Option<&'a Value> {
    let id = machine_row(s, machine)?["id"].clone();
    s["sidebar"]["pins"].as_array()?.iter().find(|p| p["machine"] == id && p["folder"] == folder)
}

#[cfg(test)]
mod tests;
