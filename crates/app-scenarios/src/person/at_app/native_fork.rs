use super::{AppExpecting as _, TheirApp as _, clicking::selects_tab};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use yori_automation::state::screen_rows;
use yori_scenario::Person;

pub(crate) mod evidence;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NativePane {
    pub(crate) pane: String,
    pub(crate) tab: String,
    pub(crate) session: String,
    pub(crate) terminal: String,
    pub(crate) machine: String,
    pub(crate) folder: String,
    terminals: BTreeSet<String>,
    panes: usize,
    tabs: usize,
}

impl NativePane {
    fn fork_of(&self, source: &Self) -> bool {
        self.machine == source.machine
            && self.folder == source.folder
            && self.pane != source.pane
            && self.tab != source.tab
            && self.session != source.session
            && self.terminal != source.terminal
            && only_child_added(&source.terminals, &self.terminals, &self.terminal)
            && self.panes == source.panes + 1
            && self.tabs == source.tabs + 1
    }
}

pub(crate) async fn source(person: &Person, program: &str, terminal: u64, machine: &str) -> Result<NativePane> {
    let id = yori_proto::id_address(terminal);
    person
        .app_expect("sees the exact source recognized as a live native agent".into(), |state| {
            let machine = state["sidebar"]["machines"].as_array()?.iter().find(|row| row["name"] == machine)?;
            let pane = state["panes"]
                .as_array()?
                .iter()
                .find(|pane| pane["terminal"] == id && pane["machine"] == machine["id"])?;
            ready(state, pane, program, "source")
        })
        .await
}

pub(crate) async fn child(person: &Person, source: &NativePane, program: &str) -> Result<NativePane> {
    person
        .app_expect("sees exactly one new live fork in its own tab, with the original unchanged".into(), |state| {
            running(state, source)?;
            let focused = focused(state)?;
            let child = ready(state, focused, program, "child")?;
            child.fork_of(source).then_some(child)
        })
        .await
}

pub(crate) async fn unchanged(person: &Person, source: &NativePane, child: &NativePane) -> Result<()> {
    person
        .app_expect("still sees both exact private live panes and only one added daemon terminal".into(), |state| {
            let original = exact(state, source)?;
            let destination = exact(state, child)?;
            (original["state"] == "running"
                && destination["state"] == "running"
                && listed_ids(state, &destination["machine"])? == child.terminals
                && state["panes"].as_array()?.len() == child.panes
                && state["tabs"].as_array()?.len() == child.tabs)
                .then_some(())
        })
        .await
}

pub(crate) async fn ping(person: &Person, pane: &NativePane, role: &str) -> Result<()> {
    person
        .step(format!("types a neutral ping into the exact {role} pane and sees its acknowledgement"), async {
            let app = person.app()?;
            selects_tab(app, |tab| tab["id"] == pane.tab).await?;
            let state = app.state().await?;
            let current = exact(&state, pane).ok_or_else(|| anyhow::anyhow!("native pane identity changed"))?;
            ensure!(current["focused"] == true && current["driving"] == true, "native pane is not focused/driven");
            app.input(json!([{"type": "text", "text": format!("{role}-ping")}, {"type": "key", "key": "enter"}]))
                .await?;
            app.until(yori_scenario::CHECK_TIMEOUT, |state| {
                let current = exact(state, pane)?;
                screen_rows(current)
                    .iter()
                    .any(|line| line.contains(&format!("native {role} acknowledged")))
                    .then_some(())
            })
            .await
            .map_err(|_| anyhow::anyhow!("native pane did not acknowledge its ping"))
        })
        .await
}

fn ready(state: &Value, pane: &Value, program: &str, role: &str) -> Option<NativePane> {
    if pane["program"] != program || pane["state"] != "running" {
        return None;
    }
    let listed = listed(state, pane)?;
    let observed = listed["mark"] == program;
    let output = screen_rows(pane).iter().any(|line| line.contains(&format!("native {role} ready")));
    if !observed || !output {
        return None;
    }
    identity(state, pane, listed["folder"].as_str()?)
}

fn identity(state: &Value, pane: &Value, folder: &str) -> Option<NativePane> {
    Some(NativePane {
        pane: pane["id"].as_str()?.into(),
        tab: pane["tab"].as_str()?.into(),
        session: pane["session"].as_str()?.into(),
        terminal: pane["terminal"].as_str()?.into(),
        machine: pane["machine"].as_str()?.into(),
        folder: folder.into(),
        terminals: listed_ids(state, &pane["machine"])?,
        panes: state["panes"].as_array()?.len(),
        tabs: state["tabs"].as_array()?.len(),
    })
}

fn listed_ids(state: &Value, machine: &Value) -> Option<BTreeSet<String>> {
    let sessions = machine_sessions(state, machine)?;
    let mut ids = BTreeSet::new();
    for session in sessions {
        session["shared"].as_bool()?;
        for terminal in session["terminals"].as_array()? {
            let id = full_id(terminal)?;
            if !ids.insert(id.to_owned()) {
                return None;
            }
        }
    }
    Some(ids)
}

fn machine_sessions<'a>(state: &'a Value, machine: &Value) -> Option<Vec<&'a Value>> {
    let row = state["sidebar"]["machines"].as_array()?.iter().find(|row| row["id"] == *machine)?;
    if row["state"] != "local" {
        return None;
    }
    let sessions: Vec<_> =
        state["sidebar"]["sessions"].as_array()?.iter().filter(|session| session["machine"] == *machine).collect();
    (row["sessions"].as_u64()? == sessions.len() as u64).then_some(sessions)
}

fn only_child_added(before: &BTreeSet<String>, after: &BTreeSet<String>, child: &str) -> bool {
    let mut expected = before.clone();
    expected.insert(child.to_owned()) && *after == expected
}

fn full_id(terminal: &Value) -> Option<&str> {
    let id = terminal["id"].as_str()?;
    let digits = id.strip_prefix('#')?;
    (digits.len() == 16 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(id)
}

fn focused(state: &Value) -> Option<&Value> {
    state["panes"].as_array()?.iter().find(|pane| pane["focused"] == true)
}

fn running<'a>(state: &'a Value, identity: &NativePane) -> Option<&'a Value> {
    exact(state, identity).filter(|pane| pane["state"] == "running")
}

fn exact<'a>(state: &'a Value, identity: &NativePane) -> Option<&'a Value> {
    state["panes"].as_array()?.iter().find(|pane| {
        pane["id"] == identity.pane
            && pane["tab"] == identity.tab
            && pane["session"] == identity.session
            && pane["terminal"] == identity.terminal
            && pane["machine"] == identity.machine
            && listed(state, pane).is_some_and(|terminal| terminal["folder"] == identity.folder)
    })
}

fn listed<'a>(state: &'a Value, pane: &Value) -> Option<&'a Value> {
    state["sidebar"]["sessions"].as_array()?.iter().find(|session| {
        session["id"] == pane["session"] && session["machine"] == pane["machine"] && session["shared"] == false
    })?["terminals"]
        .as_array()?
        .iter()
        .find(|terminal| terminal["id"] == pane["terminal"])
}

#[cfg(test)]
mod tests;
