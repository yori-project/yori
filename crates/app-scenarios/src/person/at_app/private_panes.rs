//! Taking a pane of a shared session private: dragged to a private session or
//! moved there by the command, and a drag the daemon refuses.

use super::app_state::{bar_and_strip_end, pane_of, panes};
use crate::app::App;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::terminal_steps::InTheAppsPanes as _;
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use yori_scenario::Person;
use yori_scenario::Terminal;

/// An app person taking a pane of a shared session private.
pub trait PrivatePaneSteps {
    /// As a session's Owner, they drag the pane of `t` by its bar onto
    /// the strip's end: its terminal goes on in a
    /// private session of theirs, a tab of its own there, in the same pane
    /// (`drag`; `panes[].bar.private`, `id`, `session_name`, `name`).
    /// Returns the terminal as its new session has it (`api-2/2`).
    fn drags_to_a_private_session(&self, t: &Terminal) -> impl Future<Output = Result<Terminal>> + Send;

    /// They pick "Move pane to a private session" (`pane.to-private`) on
    /// the pane of `t`: as
    /// [`Person::drags_to_a_private_session`], by the command.
    fn moves_the_pane_to_a_private_session(&self, t: &Terminal) -> impl Future<Output = Result<Terminal>> + Send;

    /// They press on the bar of the pane of `t` and move, but it doesn't
    /// lift: its bar says `why` (only a session's
    /// Owner takes a shared session's pane out of its tab).
    fn drags_the_pane_but_it_stays(&self, t: &Terminal, why: &str) -> impl Future<Output = Result<()>> + Send;
}

impl PrivatePaneSteps for Person {
    async fn drags_to_a_private_session(&self, t: &Terminal) -> Result<Terminal> {
        let app = self.app()?;
        self.step(format!("drags the pane of {t} onto the strip, into a private session"), async {
            let s = app.state().await?;
            let pane = pane_of(&s, t).ok_or_else(|| anyhow!("no pane of {self}'s shows {t}"))?.clone();
            if pane["bar"]["private"] != true {
                bail!("the pane of {t} wouldn't go to a private session: its bar says {}", pane["bar"]["private"]);
            }
            let (bar, strip) = bar_and_strip_end(&s, &pane)?;
            app.input(json!([
                {"type": "pointer", "action": "down", "x": bar.0, "y": bar.1},
                {"type": "pointer", "action": "move", "x": (bar.0 + strip.0) / 2.0, "y": (bar.1 + strip.1) / 2.0},
                {"type": "pointer", "action": "move", "x": strip.0, "y": strip.1},
            ]))
            .await?;
            let lifted = app.state().await?;
            if lifted["drag"]["kind"] != "pane" || lifted["drag"]["target"]["private"].is_null() {
                bail!("the pane of {t} isn't held over the strip to go private: the drag is {}", lifted["drag"]);
            }
            app.input(json!([{"type": "pointer", "action": "up", "x": strip.0, "y": strip.1}])).await?;
            self.now_private(app, t, &pane).await
        })
        .await
    }

    async fn moves_the_pane_to_a_private_session(&self, t: &Terminal) -> Result<Terminal> {
        let app = self.app()?;
        self.step(format!("moves the pane of {t} to a private session"), async {
            self.focuses(app, t).await?;
            let s = app.state().await?;
            let pane = pane_of(&s, t).ok_or_else(|| anyhow!("no pane of {self}'s shows {t}"))?.clone();
            app.run("pane.to-private", &[]).await?;
            self.now_private(app, t, &pane).await
        })
        .await
    }

    async fn drags_the_pane_but_it_stays(&self, t: &Terminal, why: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("drags the pane of {t}, which stays: {why:?}"), async {
            let s = app.state().await?;
            let pane = pane_of(&s, t).ok_or_else(|| anyhow!("no pane of {self}'s shows {t}"))?.clone();
            let (bar, strip) = bar_and_strip_end(&s, &pane)?;
            app.input(json!([
                {"type": "pointer", "action": "down", "x": bar.0, "y": bar.1},
                {"type": "pointer", "action": "move", "x": strip.0, "y": strip.1},
            ]))
            .await?;
            let held = app.state().await?;
            app.input(json!([{"type": "pointer", "action": "up", "x": strip.0, "y": strip.1}])).await?;
            if !held["drag"].is_null() {
                bail!("the pane of {t} lifted: the drag is {}", held["drag"]);
            }
            let id = pane["id"].clone();
            app.until(yori_scenario::CHECK_TIMEOUT, |s| {
                let p = panes(s).into_iter().find(|p| p["id"] == id)?;
                (p["refused"] == why && p["tab"] == pane["tab"]).then_some(())
            })
            .await
            .map_err(|seen| anyhow!("the bar of {t} didn't say {why:?}\n{seen}"))
        })
        .await
    }
}

/// Waiting for a pane to show its terminal in a private session.
pub(crate) trait MakesPanesPrivate {
    /// `pane`, which showed `t`, shows it in another session now, alone in
    /// a tab of its own that is shown: the same pane on the same terminal.
    async fn now_private(&self, app: &App, t: &Terminal, pane: &Value) -> Result<Terminal>;
}

impl MakesPanesPrivate for Person {
    async fn now_private(&self, app: &App, t: &Terminal, pane: &Value) -> Result<Terminal> {
        let (id, terminal) = (pane["id"].clone(), pane["terminal"].clone());
        let s = app
            .until(yori_scenario::CHECK_TIMEOUT, |s| {
                let p = panes(s).into_iter().find(|p| p["id"] == id)?;
                let moved = p["session_name"].as_str().is_some_and(|n| n != t.session()) && p["terminal"] == terminal;
                let tab = s["tabs"].as_array()?.iter().find(|x| x["id"] == p["tab"])?;
                let alone = tab["panes"].as_array().is_some_and(|a| a.len() == 1);
                (moved && alone && p["shown"] == true && p["state"] == "running").then(|| p.clone())
            })
            .await
            .map_err(|seen| anyhow!("the pane of {t} didn't go on in a private session of its own\n{seen}"))?;
        let (session, name) = (s["session_name"].as_str().unwrap_or_default(), s["name"].as_str().unwrap_or_default());
        Ok(t.in_another_session(session, name))
    }
}
