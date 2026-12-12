//! Ending a terminal someone else may be on: a tab's close by its x, the
//! question the app asks before it ends one (`prompt` of `kind` `end-watched`), the pane's
//! title it names, the footer a watcher reads once it ended, and the test
//! hook that holds a machine's listings aside.

use super::app_state::pane_of;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::expectations::AppExpecting as _;
use anyhow::{Result, anyhow};
use serde_json::json;
use yori_automation::state;
use yori_scenario::{CHECK_TIMEOUT, Expect, Machine, Person, Terminal};

/// An app person and the question before a terminal others may be on ends.
pub trait EndQuestionSteps {
    /// They close the tab that has the pane of `t` by its x, which shows
    /// while the pointer is over the tab (`Close tab <title>`).
    fn closes_the_tab_of(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;

    /// The app asks, as its question about ending a terminal others may be
    /// on, exactly `words` (`prompt`: `kind` `end-watched`, `text`).
    fn is_asked_to_end(&self, words: &str) -> Expect<'_>;

    /// No question is open (`prompt` is null).
    fn is_asked_nothing(&self) -> Expect<'_>;

    /// What the pane of `t` is called, as a question or a footer names its
    /// terminal (`panes[].title`).
    fn title_of_the_pane_of(&self, t: &Terminal) -> impl Future<Output = Result<String>> + Send;

    /// The footer says exactly `words` (`footer`).
    fn sees_the_footer(&self, words: &str) -> Expect<'_>;

    /// Their app keeps every listing `machine` sends aside, taking none in
    /// (`hold-listing`, for an app a test started), until
    /// [`EndQuestionSteps::takes_the_listing_of`].
    fn holds_the_listing_of(&self, machine: &Machine) -> impl Future<Output = Result<()>> + Send;

    /// Their app takes in the latest listing `machine` sent while it was
    /// held, and holds its listings no more (`take-listing`).
    fn takes_the_listing_of(&self, machine: &Machine) -> impl Future<Output = Result<()>> + Send;
}

impl EndQuestionSteps for Person {
    async fn closes_the_tab_of(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("closes the tab of {t} by its x"), async {
            let s = app.state().await?;
            let pane = pane_of(&s, t).ok_or_else(|| anyhow!("no pane of {self}'s shows {t}"))?;
            let tab = s["tabs"]
                .as_array()
                .and_then(|tabs| tabs.iter().find(|tab| tab["id"] == pane["tab"]))
                .ok_or_else(|| anyhow!("no tab has the pane of {t}"))?;
            let r = &tab["rect"];
            let (x, y) = (r["x"].as_f64().unwrap_or(0.0) + 8.0, r["y"].as_f64().unwrap_or(0.0) + 8.0);
            app.input(json!([{"type": "pointer", "action": "move", "x": x, "y": y}])).await?;
            let close = app
                .until(CHECK_TIMEOUT, |s| state::button(s, "Close tab").map(|b| b["rect"].clone()))
                .await
                .map_err(|seen| anyhow!("the tab of {t} shows no x under the pointer\n{seen}"))?;
            app.click(&close).await
        })
        .await
    }

    fn is_asked_to_end(&self, words: &str) -> Expect<'_> {
        let words = words.to_string();
        self.app_expect(format!("is asked {words:?}"), move |s| {
            let p = &s["prompt"];
            (p["kind"] == "end-watched" && p["text"] == words.as_str()).then_some(())
        })
    }

    fn is_asked_nothing(&self) -> Expect<'_> {
        self.app_expect("is asked nothing".to_string(), |s| s["prompt"].is_null().then_some(()))
    }

    async fn title_of_the_pane_of(&self, t: &Terminal) -> Result<String> {
        let s = self.app()?.state().await?;
        let pane = pane_of(&s, t).ok_or_else(|| anyhow!("no pane of {self}'s shows {t}"))?;
        pane["title"].as_str().map(str::to_string).ok_or_else(|| anyhow!("the pane of {t} has no title: {pane}"))
    }

    fn sees_the_footer(&self, words: &str) -> Expect<'_> {
        let words = words.to_string();
        self.app_expect(format!("sees the footer say {words:?}"), move |s| {
            (s["footer"] == words.as_str()).then_some(())
        })
    }

    async fn holds_the_listing_of(&self, machine: &Machine) -> Result<()> {
        let app = self.app()?;
        self.step(format!("has their app hold {}'s listings aside", machine.name()), async {
            app.ask(json!({"cmd": "hold-listing", "machine": machine.name()})).await.map(|_| ())
        })
        .await
    }

    async fn takes_the_listing_of(&self, machine: &Machine) -> Result<()> {
        let app = self.app()?;
        self.step(format!("has their app take in {}'s listing", machine.name()), async {
            app.ask(json!({"cmd": "take-listing", "machine": machine.name()})).await.map(|_| ())
        })
        .await
    }
}
