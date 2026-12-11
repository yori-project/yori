//! Adding a server over SSH from Add a machine: its address typed in the card,
//! and the card following `yori connect` step by step until it has installed.

use super::app_state::{machine_row, panes};
use super::clicking::click_labelled;
use super::machines::MachineState;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::expectations::AppExpecting as _;
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::Duration;
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Server;
use yori_scenario::server_build_version;

/// How long an SSH install's steps may take, from the go-ahead to its
/// end: copying a build and starting a daemon are slower than a check.
const INSTALL_WAIT: Duration = Duration::from_secs(60);

// Adding a server over SSH from Add a machine (S-097):
// its address typed in the card, and the card following `yori connect
// --events` step by step (`connect.run`, scenarios.md "App people"). The
// app's `yori connect` is the run's, with the run's ssh (`crate::app`).
/// An app person adding a server over SSH from Add a machine.
pub trait AddOverSshSteps {
    /// In Add a machine's card, they type `server`'s SSH address
    /// (`alice@studio`) into "Or an address" (`SSH address`, the field)
    /// and click Add address: `yori connect` starts in a tab behind the
    /// card, which follows it. Returns its pane (`connect.run.pane`).
    fn adds_over_ssh(&self, server: &Server) -> impl Future<Output = Result<String>> + Send;

    /// With nothing asked of them (its questions are
    /// answered yes, a new host key accepted), the card ticks each step in
    /// turn, never going back and never failing, until the run says it
    /// installed `server`. As it runs, Looking says what it found (no Yori
    /// there yet), and the plan to install is shown: the build copied over
    /// ssh, its size and SHA-256, its daemon started, `server` letting
    /// this machine in as its owner, recorded here. Read every
    /// [`crate::app::POLL`] while it runs.
    fn sees_the_steps_tick_until_installed(&self, server: &Server) -> impl Future<Output = Result<()>> + Send;

    /// The sidebar's row for `server` says it is `state`.
    fn sees_the_server(&self, server: &Server, state: MachineState) -> Expect<'_>;

    /// The tab of the run whose pane was `pane` has closed: no pane is
    /// `pane`, and the card has no run.
    fn sees_the_runs_tab_closed(&self, pane: &str) -> Expect<'_>;

    /// Their Machines card for `server` says its daemon runs the release of
    /// the build it was sent (`yori_scenario::server_build_version`), as
    /// that daemon tells this machine: a daemon says its release, never its
    /// commit. Once a server is
    /// installed, the app's end checks its daemon runs its build this way,
    /// through the daemon's word: it can't read the daemon's own name for a
    /// build.
    fn sees_the_server_run_the_build_it_was_sent(&self, server: &Server) -> impl Future<Output = Result<()>> + Send;
}

impl AddOverSshSteps for Person {
    async fn adds_over_ssh(&self, server: &Server) -> Result<String> {
        let app = self.app()?;
        let dest = server.destination();
        let what = format!("types {dest} into Add a machine's SSH address and clicks Add address");
        self.step(what, async {
            app.until(yori_scenario::CHECK_TIMEOUT, |s| {
                (s["connect"]["card"] == true && s["connect"]["shows"] == "list").then_some(())
            })
            .await
            .map_err(|seen| anyhow!("Add a machine's card isn't open on its list\n{seen}"))?;
            click_labelled(app, "SSH address").await?;
            app.input(json!([{"type": "ime", "commit": dest}])).await?;
            app.until(yori_scenario::CHECK_TIMEOUT, |s| {
                (s["connect"]["fields"]["address"] == dest.as_str()).then_some(())
            })
            .await
            .map_err(|seen| anyhow!("its SSH address field doesn't say {dest}\n{seen}"))?;
            click_labelled(app, "Add address").await?;
            app.until(yori_scenario::CHECK_TIMEOUT, |s| {
                let run = &s["connect"]["run"];
                (run["dest"] == dest.as_str()).then(|| run["pane"].as_str().map(str::to_string)).flatten()
            })
            .await
            .map_err(|seen| anyhow!("no run of `yori connect {dest}` started\n{seen}"))
        })
        .await
    }

    async fn sees_the_steps_tick_until_installed(&self, server: &Server) -> Result<()> {
        let app = self.app()?;
        let name = server.name().to_string();
        let what = format!(
            "sees, without being asked anything, what it found and the plan to install on {name}, and Copying \
             Yori, Starting it, Trusting this machine and Connecting ticked in turn, until it is installed"
        );
        self.step(what, async {
            let parts = [
                "over ssh to ~/.local/bin/yori".to_string(),
                " MB, SHA-256 ".into(),
                "start its daemon".into(),
                format!("{name} will let this machine"),
                "in as its owner".into(),
                format!("record it here as {name}"),
            ];
            let deadline = tokio::time::Instant::now() + INSTALL_WAIT;
            let (mut ticked, mut under_way, mut seen) = (0usize, false, Vec::<String>::new());
            let (mut found, mut plan) = (None::<String>, None::<Value>);
            loop {
                let s = app.state().await?;
                let run = &s["connect"]["run"];
                if run.is_null() {
                    // Ended, and its tab closed: what it said is the footer's.
                    break;
                }
                let steps = run["steps"].as_array().cloned().unwrap_or_default();
                if let Some(failed) = steps.iter().find(|x| x["state"] == "failed") {
                    bail!("the step {} failed: {}", failed["label"], run["failed"]);
                }
                let done = steps.iter().take_while(|x| x["state"] == "done").count();
                if done < ticked {
                    bail!("a step ticked went back: {run}");
                }
                ticked = done;
                if let Some(now) = steps.iter().find(|x| x["state"] == "current") {
                    let label = now["label"].as_str().unwrap_or_default().to_string();
                    under_way |= ["copy", "start", "trust", "connect"].iter().any(|id| now["step"] == *id);
                    if seen.last() != Some(&label) {
                        seen.push(label);
                    }
                }
                if let Some(detail) = steps.iter().find(|x| x["step"] == "look").and_then(|x| x["detail"].as_str()) {
                    found = Some(detail.to_string());
                }
                if run["plan"].is_object() {
                    plan = Some(run["plan"].clone());
                }
                if run["state"] == "done" {
                    if done != steps.len() || run["done"]["result"] != "installed" {
                        bail!("it ended without every step ticked, or installed: {run}");
                    }
                    break;
                }
                if run["state"] != "running" {
                    bail!("it ended {}: {run}", run["state"]);
                }
                if tokio::time::Instant::now() >= deadline {
                    bail!("it hadn't ended within {} s: {run}", INSTALL_WAIT.as_secs());
                }
                tokio::time::sleep(crate::app::POLL).await;
            }
            if !under_way {
                bail!("no step after the go-ahead was ever seen under way (seen: {})", seen.join(", "));
            }
            if !found.as_deref().is_some_and(|f| f.contains("no yori there yet")) {
                bail!("Looking never said there was no Yori there yet: {found:?}");
            }
            let Some(plan) = plan else { bail!("no plan was shown") };
            let items: Vec<&str> = plan["items"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let items = items.join(" ");
            if plan["kind"] != "install" {
                bail!("the plan shown wasn't to install: {plan}");
            }
            if let Some(part) = parts.iter().find(|p| !items.contains(p.as_str())) {
                bail!("the plan shown doesn't say {part:?}: {plan}");
            }
            Ok(())
        })
        .await
    }

    fn sees_the_server(&self, server: &Server, state: MachineState) -> Expect<'_> {
        let name = server.name().to_string();
        self.app_expect(format!("sees {name} {} in the sidebar", state.word()), move |s| {
            machine_row(s, &name).filter(|m| m["state"] == state.word()).map(|_| ())
        })
    }

    fn sees_the_runs_tab_closed(&self, pane: &str) -> Expect<'_> {
        let pane = pane.to_string();
        self.app_expect(format!("sees the run's tab ({pane}) closed"), move |s| {
            (s["connect"]["run"].is_null() && panes(s).iter().all(|p| p["id"] != pane.as_str())).then_some(())
        })
    }

    async fn sees_the_server_run_the_build_it_was_sent(&self, server: &Server) -> Result<()> {
        let built = server_build_version().await?;
        let sent = yori_version::Version::parse(&built).release.to_string();
        let name = server.name().to_string();
        let what =
            format!("sees {name}'s Machines card say its daemon runs {sent}, the release of the build it was sent");
        let expect = Expect::new(self.steps().clone(), self.name(), what, move |within| async move {
            let app = self.app()?;
            let last = Mutex::new(None);
            app.until(within, |s| {
                let runs = card_runs(s, &name);
                *last.lock().unwrap() = runs.map(str::to_string);
                (runs == Some(sent.as_str())).then_some(())
            })
            .await
            .map_err(|seen| {
                let runs = last.lock().unwrap().clone().unwrap_or_else(|| "no version".into());
                anyhow!("{name} was sent a build of {sent}, but its card says its daemon runs {runs}\n{seen}")
            })
        });
        expect.await
    }
}

/// The version `machine`'s Machines card says its daemon runs
/// (`settings.machines.cards[].version.runs`), once the daemon has said.
fn card_runs<'a>(state: &'a Value, machine: &str) -> Option<&'a str> {
    let cards = state["settings"]["machines"]["cards"].as_array()?;
    cards.iter().find(|c| c["name"] == machine)?["version"]["runs"].as_str()
}

#[cfg(test)]
mod tests {
    use super::card_runs;
    use serde_json::json;

    #[test]
    fn a_card_says_the_version_its_daemon_runs_once_it_has_said() {
        let state = json!({"settings": {"machines": {"cards": [
            {"name": "build", "version": {"runs": "0.4.1+aaaaaaa.local"}},
            {"name": "studio", "version": {"runs": null}},
        ]}}});
        assert_eq!(card_runs(&state, "build"), Some("0.4.1+aaaaaaa.local"));
        assert_eq!(card_runs(&state, "studio"), None);
        assert_eq!(card_runs(&state, "web"), None);
        assert_eq!(card_runs(&json!({}), "build"), None);
    }
}
