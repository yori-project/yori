//! Where a snippet runs, in the app: what Enter would do as Jump anywhere's
//! footer says it, and the pane in front, whose terminal the app started and
//! the story never named.

use crate::person::SnippetSteps as _;
use crate::person::at_app::AppExpecting as _;
use crate::person::at_app::AppSteps as _;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use yori_automation::state::screen_rows;
use yori_scenario::{CHECK_TIMEOUT, Expect, Machine, Person, poll};

/// An app person and where their snippets run.
pub trait SnippetTargetSteps {
    /// Jump anywhere, with the snippet `name` selected, says Enter does
    /// `what` (`run in new shell on build`); they close it.
    fn sees_enter_would(&self, name: &str, what: &str) -> impl Future<Output = Result<()>> + Send;

    /// The focused pane's terminal runs on `machine`, and `line` is a whole
    /// row of its screen.
    fn sees_in_front(&self, machine: &Machine, line: &str) -> Expect<'_>;

    /// They type `text` at whatever has the keyboard.
    fn types_in_front(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// Exactly `count` panes are open, in every tab, the one the app itself
    /// opened with among them.
    fn sees_panes_open(&self, count: usize) -> Expect<'_>;
}

impl SnippetTargetSteps for Person {
    async fn sees_enter_would(&self, name: &str, what: &str) -> Result<()> {
        self.selects_the_snippet(name).await?;
        let app = self.app()?;
        self.step(format!("sees that Enter would {what:?}"), async {
            let said = poll(CHECK_TIMEOUT, || async {
                let s = app.ask(json!({"cmd": "state", "texts": true})).await.map_err(|e| e.to_string())?;
                let texts = s["texts"].as_array().map(Vec::as_slice).unwrap_or_default();
                let drawn: Vec<&str> = texts.iter().filter_map(|text| text["text"].as_str()).collect();
                if drawn.contains(&what) { Ok(()) } else { Err(format!("the window draws {drawn:?}")) }
            });
            said.await.map_err(|seen| anyhow!("{seen}"))
        })
        .await?;
        self.presses("escape").await
    }

    fn sees_in_front(&self, machine: &Machine, line: &str) -> Expect<'_> {
        let (machine, line) = (machine.name().to_string(), line.to_string());
        self.app_expect(format!("sees {line:?} in the pane in front, on {machine}"), move |s| {
            let pane = panes(s).iter().find(|p| p["focused"] == true)?;
            let there = machine_called(s, &machine)?["id"] == pane["machine"];
            (there && screen_rows(pane).iter().any(|row| row.trim_end() == line)).then_some(())
        })
    }

    async fn types_in_front(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("types {text:?} in the pane in front"), async {
            app.input(json!([{"type": "text", "text": text}])).await
        })
        .await
    }

    fn sees_panes_open(&self, count: usize) -> Expect<'_> {
        self.app_expect(format!("sees {count} panes open"), move |s| (panes(s).len() == count).then_some(()))
    }
}

fn panes(s: &Value) -> &[Value] {
    s["panes"].as_array().map(Vec::as_slice).unwrap_or_default()
}

/// The sidebar's row of the machine called `name`.
fn machine_called<'a>(s: &'a Value, name: &str) -> Option<&'a Value> {
    s["sidebar"]["machines"].as_array()?.iter().find(|m| m["name"] == name)
}
