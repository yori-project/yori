//! Agents as `state` says them: the agents section's rows and the Agents view.

use super::super::workspace::Workspace;
use super::super::{agent_list, sidebar};
use crate::language::Said;
use crate::model::blocks::Block;
use serde_json::{Value, json};

/// The rows of the window's first list of agents (`sidebar.agents[]`): each
/// agent (a catalog program, or one that reports), by its
/// catalog id (null outside the catalog), where it runs and its state.
/// The UI adds each drawn row's `rect`.
pub(super) fn agents(w: &Workspace) -> Value {
    let every_agent = w.first_block(Block::Agents).is_some_and(|list| list.draws.every_agent);
    let agents = if every_agent { agent_list::unhidden(w) } else { sidebar::agents(w) };
    agents.iter().map(|a| agent(w, a)).collect()
}

/// One agent as `state` says it, in the agents section and the Agents
/// view alike.
fn agent(w: &Workspace, a: &super::super::agent_list::Listed) -> Value {
    let state = w_state(a);
    let shown = |said: &Said| w.languages.show(said).text().to_string();
    json!({
        "program": a.program,
        "name": shown(&a.name),
        "title": shown(&a.line),
        "line": shown(&a.line),
        "place": shown(&a.place()),
        "address": a.address,
        "mark": a.mark.letters,
        "mark_svg": a.mark.icon.as_ref().map(|s| s.name()),
        "generic_mark": a.program.is_none(),
        "machine": a.machine.as_str(),
        "session": a.session.as_str(),
        "terminal": a.terminal.as_str(),
        "state": state,
        // Its group: "needs you", "finished", "working",
        // "idle", "exited"; how long it has been in it, in seconds, where
        // that is known; and what it needs.
        "group": a.state.label().to_lowercase(),
        "held_secs": a.held.map(|h| h.as_secs()),
        "needs": a.needs.map(|n| format!("{n:?}").to_lowercase()),
        "reports": a.reports,
        "mine": a.mine(),
        "started_by": a.started_by.as_ref().map(|p| json!({"name": p.name, "you": p.is_you})),
        "driver": a.driver.as_ref().map(|d| json!({"name": d.name, "you": d.is_you})),
    })
}

/// The Agents view, null while it isn't open: its
/// tab, whether it is shown, its choices, what it says when it lists
/// nothing, and its groups, each with its rows as the agents section's
/// ([`agent`]) and what the row says besides (`who`, `age`, `button`).
/// The window adds each row's `rect` and `button_rect` as drawn, and
/// `dropped` (`"who"`, `"age"`), what a narrow view left out.
pub(super) fn agents_view(w: &Workspace) -> Value {
    let Some(tab) = w.agents_view.tab else { return Value::Null };
    let shown = |said: Said| w.languages.show(&said).text().to_string();
    let listing = w.agents_listing();
    let groups: Vec<Value> = listing
        .groups
        .iter()
        .map(|g| {
            let (group, machine) = match &g.heading {
                super::super::agents_view::Heading::State(state) => (state.label().to_lowercase(), Value::Null),
                super::super::agents_view::Heading::Machine(m, _) => ("machine".to_string(), json!(m.as_str())),
            };
            let rows: Vec<Value> = g
                .rows
                .iter()
                .map(|r| {
                    let mut row = agent(w, &r.agent);
                    row["who"] = json!(r.who.clone().map(shown).unwrap_or_default());
                    row["age"] = json!(r.age.clone().map(|age| shown(age.into())));
                    row["button"] = json!(shown(r.button.label().into()));
                    row["role"] = json!(r.agent.role.map(|role| format!("{role:?}").to_lowercase()));
                    row
                })
                .collect();
            json!({"group": group, "machine": machine, "title": shown(g.title()), "count": g.rows.len(), "rows": rows})
        })
        .collect();
    json!({
        "tab": tab.to_string(),
        "pane": w.agents_view.pane.map(|p| p.to_string()),
        "shown": w.agents_view_shown(),
        "order": w.agents_view.order.word(),
        "mine_only": w.agents_view.mine_only,
        "empty": listing.empty.map(|empty| shown(empty.into())),
        "groups": groups,
        "dropped": Vec::<String>::new(),
    })
}

/// "running", "exited" or "unreachable", as the section said before M7.
fn w_state(a: &super::super::agent_list::Listed) -> &'static str {
    match a.terminal_state {
        yori_client::TerminalState::Running => "running",
        yori_client::TerminalState::Unreachable => "unreachable",
        _ => "exited",
    }
}
