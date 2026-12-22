//! An app person clicking a button that is drawn only while the pointer is
//! over what holds it: a changes view's row or hunk shows its Discard
//! icon only while hovered.

use crate::person::at_app::AppSteps as _;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow};
use serde_json::json;
use yori_automation::state;
use yori_scenario::Person;

/// An app person pointing before they click.
pub trait PointingSteps {
    /// Remember a visible control for a delayed click after a view change.
    fn remembers_button(&self, label: &str) -> impl Future<Output = Result<serde_json::Value>> + Send;
    /// Replay a user click at a previously recorded position.
    fn clicks_previous_position(&self, rect: &serde_json::Value) -> impl Future<Output = Result<()>> + Send;
    /// Move the pointer onto the button labelled `over` (a file's row,
    /// by its path, or its checkbox, "Stage <path>", where Staged lists the
    /// path too; a hunk's Stage hunk), wait until the button labelled
    /// `label` is drawn, and click it.
    fn clicks_while_pointing_at(&self, over: &str, label: &str) -> impl Future<Output = Result<()>> + Send;
}

impl PointingSteps for Person {
    async fn remembers_button(&self, label: &str) -> Result<serde_json::Value> {
        let s = self.app()?.state().await?;
        Ok(state::button(&s, label).ok_or_else(|| anyhow!("missing {label}"))?["rect"].clone())
    }
    async fn clicks_previous_position(&self, rect: &serde_json::Value) -> Result<()> {
        self.step("clicks where the control used to be".into(), self.app()?.click(rect)).await
    }
    async fn clicks_while_pointing_at(&self, over: &str, label: &str) -> Result<()> {
        let app = self.app()?;
        let s = app.state().await?;
        let rect = state::button(&s, over)
            .map(|b| b["rect"].clone())
            .ok_or_else(|| anyhow!("there is no {over:?} to point at; the buttons are: {:?}", state::labels(&s)))?;
        let (x, y) = yori_automation::centre(&rect).ok_or_else(|| anyhow!("{over:?} has no place: {rect}"))?;
        app.input(json!([{"type": "pointer", "action": "move", "x": x, "y": y}])).await?;
        app.until(yori_scenario::CHECK_TIMEOUT, |s| state::button(s, label).map(|_| ()))
            .await
            .map_err(|seen| anyhow!("pointing at {over:?} drew no {label:?}\n{seen}"))?;
        self.clicks(label).await
    }
}
