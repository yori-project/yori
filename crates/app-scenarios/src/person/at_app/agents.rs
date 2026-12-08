//! Agents as the app shows them: the sidebar's agents section, its rows and
//! the group each agent is in.

use super::app_state::{machine_row, terminal_id};
use crate::person::at_app::expectations::AppExpecting as _;
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::{Machine, Terminal};

/// An app person's view of agents: the sidebar's agents section, its rows and
/// their groups (`sidebar.agents[]`'s `group`, from the
/// daemon's seen).
pub trait AgentSteps {
    /// The sidebar's agents section has `program` on `machine`, `state`
    /// (`sidebar.agents[]`: `program`, `machine` (its `id`), `terminal`,
    /// `state`, `rect`).
    fn sees_agent_row(&self, program: &str, machine: &Machine, state_text: &str) -> Expect<'_>;

    /// The agents section shows `t`'s agent in `group` ("needs you",
    /// "finished", "working", "idle" or "exited": `sidebar.agents[].group`).
    fn sees_agent_shown(&self, t: &Terminal, group: &str) -> Expect<'_>;
}

impl AgentSteps for Person {
    fn sees_agent_row(&self, program: &str, machine: &Machine, state_text: &str) -> Expect<'_> {
        let (program, name, want) = (program.to_string(), machine.name().to_string(), state_text.to_string());
        self.drawn_expect(
            format!("sees {program} on {name} in the agents section, {want:?}"),
            "sidebar.agents",
            move |s| {
                let id = machine_row(s, &name)?["id"].clone();
                s["sidebar"]["agents"]
                    .as_array()?
                    .iter()
                    .find(|a| a["program"] == program.as_str() && a["machine"] == id && a["state"] == want.as_str())?;
                Some(())
            },
        )
    }

    fn sees_agent_shown(&self, t: &Terminal, group: &str) -> Expect<'_> {
        let (t2, want) = (t.clone(), group.to_string());
        self.drawn_expect(format!("sees {t}'s agent shown as {want:?}"), "sidebar.agents", move |s| {
            let machine = machine_row(s, t2.machine())?["id"].clone();
            let row = s["sidebar"]["agents"].as_array()?.iter().find(|a| {
                a["machine"] == machine
                    && match terminal_id(s, &t2) {
                        Some(id) => a["terminal"] == id.as_str(),
                        None => a["address"] == t2.address(),
                    }
            })?;
            (row["group"] == want.as_str()).then_some(())
        })
    }
}
