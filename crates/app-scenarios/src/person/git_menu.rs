//! An app person at a changes view's git menu: picking
//! its rows, typing in the field under the header and in a picker, and
//! what the last action said. Each reads the git menu's `state` in
//! `changes` (scenarios.md, "App people").

use crate::person::at_app::AppExpecting as _;
use crate::person::at_app::AppSteps as _;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use yori_scenario::Expect;
use yori_scenario::Person;

/// An app person at a changes view's git menu.
pub trait GitMenuSteps {
    /// Open the git menu (the changes view's "⋯" button) and click each
    /// of `rows` in turn: a submenu's row as it is named (`Stash ▸`), then
    /// the row in it. Each is clicked once the menu shows it.
    fn picks_from_the_git_menu(&self, rows: &[&str]) -> impl Future<Output = Result<()>> + Send;

    /// Type `text`, a key at a time, into what has the keyboard over the
    /// changes view: the field under its header (a stash's message, a
    /// branch's new name), or a picker's filter, once one is open.
    fn types_in_the_git_menu(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// The changes view's last action has finished and said something
    /// with `text` in it, having worked (`ok`) or not: its `outcome`
    /// (`ok`, `text`, `run_in_terminal`).
    fn sees_git_outcome(&self, ok: bool, text: &str) -> Expect<'_, Value>;
}

impl GitMenuSteps for Person {
    async fn picks_from_the_git_menu(&self, rows: &[&str]) -> Result<()> {
        self.clicks("Git menu").await?;
        for row in rows {
            // By its whole name: "Stash" is a row of "Stash ▸"'s submenu.
            let named = row.to_string();
            let listed =
                move |s: &Value| s["buttons"].as_array()?.iter().any(|b| b["label"] == named.as_str()).then_some(());
            self.app_expect(format!("sees the git menu's {row:?}"), listed).await?;
            self.clicks(row).await?;
        }
        Ok(())
    }

    async fn types_in_the_git_menu(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("types {text:?} in the changes view's field"), async {
            app.until(yori_scenario::CHECK_TIMEOUT, |s| {
                let c = &s["changes"];
                (!c["field"].is_null() || c["picker"]["listed"] == true).then_some(())
            })
            .await
            .map_err(|seen| anyhow!("no field or picker of the changes view has the keyboard\n{seen}"))?;
            app.input(json!([{"type": "text", "text": text}])).await
        })
        .await
    }

    fn sees_git_outcome(&self, ok: bool, text: &str) -> Expect<'_, Value> {
        let wanted = text.to_string();
        let how = if ok { "worked" } else { "failed" };
        self.app_expect(format!("sees the git action {how}, saying {text:?}"), move |s| {
            let c = &s["changes"];
            let said = c["outcome"]["text"].as_str()?;
            (c["busy"] == false && c["reading"] == false && c["outcome"]["ok"] == ok && said.contains(&wanted))
                .then(|| c["outcome"].clone())
        })
    }
}
