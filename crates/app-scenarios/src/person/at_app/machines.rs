//! Machines in the app's sidebar: the state each is shown in and a watch on
//! it, clicking and starring one, the tab of a machine, and a machine no
//! longer listed.

use super::app_state::{has_field, machine_row};
use super::clicking::settled;
use crate::person::at_app::AppSteps as _;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::expectations::AppExpecting as _;
use anyhow::{Result, anyhow, bail};
use std::sync::Arc;
use std::time::Duration;
use yori_scenario::Expect;
use yori_scenario::Machine;
use yori_scenario::Person;

/// A machine's state in the sidebar: `sidebar.machines[].state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineState {
    /// This machine (`"local"`).
    Local,
    /// Connected directly (`"direct"`; its round trip is `detail`, `18 ms`).
    Direct,
    /// Connected and then silent (`"not-answering"`).
    NotAnswering,
    /// Not reached (`"offline"`; `detail` says since when).
    Offline,
    /// It refused this home's key: it no longer trusts this machine, and
    /// isn't dialed again (`"not-trusted"`).
    NotTrusted,
}

impl MachineState {
    /// How `state` says it.
    pub fn word(self) -> &'static str {
        match self {
            MachineState::Local => "local",
            MachineState::Direct => "direct",
            MachineState::NotAnswering => "not-answering",
            MachineState::Offline => "offline",
            MachineState::NotTrusted => "not-trusted",
        }
    }
}

/// A look, kept up, at what the sidebar says of one machine
/// ([`Person::watches_machine`]).
pub struct MachineWatch {
    person: Person,
    machine: String,
    stop: Arc<std::sync::atomic::AtomicBool>,
    seen: tokio::task::JoinHandle<Vec<(String, tokio::time::Instant)>>,
}

impl MachineWatch {
    /// How often it looks.
    pub const EVERY: Duration = Duration::from_millis(20);

    /// The watch ends: in none of its looks did the row say `state`
    /// sooner than `after` from when it first said anything but what it
    /// said as the watch began (less half a second, for the look that
    /// saw the change late). A step, which says each state it did see,
    /// in order, and how long after that first change. For a state a
    /// product rule allows only once some time has passed: however long
    /// the machine takes over what is watched, the rule is what is
    /// checked.
    pub async fn never_saw_sooner_than(mut self, state: MachineState, after: Duration) -> Result<()> {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let seen = (&mut self.seen).await.map_err(|e| anyhow!("the watch of {} ended badly: {e}", self.machine))?;
        let changed = seen.get(1).map(|(_, at)| *at);
        let since = |at: tokio::time::Instant| changed.map_or(Duration::ZERO, |c| at.saturating_duration_since(c));
        let said: Vec<String> =
            seen.iter().map(|(state, at)| format!("{state} at {}", yori_scenario::secs(since(*at)))).collect();
        let what = format!(
            "never saw {} {} sooner than {} after its row first changed (it was: {})",
            self.machine,
            state.word(),
            yori_scenario::secs(after),
            said.join(", ")
        );
        let slack = Duration::from_millis(500);
        self.person
            .step(what, async {
                if let Some((_, at)) = seen.iter().find(|(s, at)| s == state.word() && since(*at) + slack < after) {
                    bail!(
                        "the sidebar said {} was {} only {} after its row first changed: it was {}",
                        self.machine,
                        state.word(),
                        yori_scenario::secs(since(*at)),
                        said.join(", then ")
                    );
                }
                Ok(())
            })
            .await
    }
}

impl Drop for MachineWatch {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// An app person and machines in the sidebar: their states, clicking and
/// starring one, a machine's tab.
pub trait MachineSteps {
    /// The sidebar's row for `machine` says it is `state`
    /// (`sidebar.machines[]`: `id`, `name`, `state`, `detail`, `rect`).
    fn sees_machine(&self, machine: &Machine, state: MachineState) -> Expect<'_>;

    /// From now on, look at what the sidebar's row for `machine` says,
    /// every [`MachineWatch::EVERY`], until the watch is asked what it
    /// saw ([`MachineWatch::never_saw_sooner_than`]): for what must not
    /// show while something else happens. A state shown for less than
    /// that may pass unseen, so it proves a state was absent only if the
    /// state would have lasted (an offline machine is dialed again 250 ms
    /// later at the soonest). Not a step by itself.
    fn watches_machine(&self, machine: &Machine) -> Result<MachineWatch>;

    /// Click `machine`'s row in the sidebar (`sidebar.machines[].rect`).
    fn clicks_machine(&self, machine: &Machine) -> impl Future<Output = Result<()>> + Send;

    /// Star `machine` (its row's star, the button `Star <machine>`).
    fn stars(&self, machine: &Machine) -> impl Future<Output = Result<()>> + Send;

    /// The tab shown is one of `machine`'s (`tabs[].group.machine` is its
    /// row's `id`).
    fn sees_the_tab_of(&self, machine: &Machine) -> Expect<'_>;

    /// The sidebar lists no machine called `name`.
    fn sees_no_machine(&self, name: &str) -> Expect<'_>;
}

impl MachineSteps for Person {
    fn sees_machine(&self, machine: &Machine, state: MachineState) -> Expect<'_> {
        let name = machine.name().to_string();
        self.drawn_expect(format!("sees {name} {} in the sidebar", state.word()), "sidebar.machines", move |s| {
            machine_row(s, &name).filter(|m| m["state"] == state.word()).map(|_| ())
        })
    }

    fn watches_machine(&self, machine: &Machine) -> Result<MachineWatch> {
        let app = self.app()?.clone();
        let name = machine.name().to_string();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen = tokio::spawn({
            let (stop, name) = (stop.clone(), name.clone());
            async move {
                let mut seen: Vec<(String, tokio::time::Instant)> = Vec::new();
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    if let Ok(s) = app.state().await
                        && let Some(state) = machine_row(&s, &name).and_then(|m| m["state"].as_str())
                        && seen.last().is_none_or(|(last, _)| last != state)
                    {
                        seen.push((state.to_string(), tokio::time::Instant::now()));
                    }
                    tokio::time::sleep(MachineWatch::EVERY).await;
                }
                seen
            }
        });
        Ok(MachineWatch { person: self.clone(), machine: name, stop, seen })
    }

    async fn clicks_machine(&self, machine: &Machine) -> Result<()> {
        let app = self.app()?;
        self.step(format!("clicks {} in the sidebar", machine.name()), async {
            let s = app.state().await?;
            if !has_field(&s, "sidebar.machines") {
                bail!("the app's state has no `sidebar.machines` yet");
            }
            let Some(row) = machine_row(&s, machine.name()) else {
                bail!("the sidebar lists no machine called {}: {}", machine.name(), s["sidebar"]["machines"]);
            };
            let rect = settled(app, row["rect"].clone(), |s| machine_row(s, machine.name()).map(|r| r["rect"].clone()))
                .await?
                .ok_or_else(|| anyhow!("{}'s row went before it could be clicked", machine.name()))?;
            app.click(&rect).await
        })
        .await
    }

    async fn stars(&self, machine: &Machine) -> Result<()> {
        self.clicks(&format!("Star {}", machine.name())).await
    }

    fn sees_the_tab_of(&self, machine: &Machine) -> Expect<'_> {
        let name = machine.name().to_string();
        self.drawn_expect(format!("sees a tab of {name} shown"), "tabs[].group", move |s| {
            let id = machine_row(s, &name)?["id"].clone();
            let shown = s["tabs"].as_array()?.iter().find(|t| t["shown"] == true)?;
            (!id.is_null() && shown["group"]["machine"] == id).then_some(())
        })
    }

    fn sees_no_machine(&self, name: &str) -> Expect<'_> {
        let name = name.to_string();
        self.app_expect(format!("sees no {name} in the sidebar"), move |s| {
            let rows = s["sidebar"]["machines"].as_array()?;
            (!rows.is_empty() && machine_row(s, &name).is_none()).then_some(())
        })
    }
}
