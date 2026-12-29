//! Layouts in the app person's own config folder.
use super::at_app::TheirApp as _;
use anyhow::Result;
use yori_scenario::Person;

/// A layout the person wrote.
pub trait LayoutSteps {
    /// The tabs in strip order, independent of which has the focus.
    fn open_tabs(&self) -> impl Future<Output = Result<Vec<String>>> + Send;
    /// Save a layout called work.
    fn saves_layout(&self, text: &str) -> impl Future<Output = Result<()>> + Send;
}

impl LayoutSteps for Person {
    async fn open_tabs(&self) -> Result<Vec<String>> {
        let state = self.app()?.state().await?;
        let tabs = state["tabs"].as_array().ok_or_else(|| anyhow::anyhow!("no tab list"))?;
        tabs.iter()
            .map(|tab| tab["id"].as_str().map(str::to_owned).ok_or_else(|| anyhow::anyhow!("no tab id")))
            .collect()
    }
    async fn saves_layout(&self, text: &str) -> Result<()> {
        self.step("saves the work layout".into(), async { self.app()?.writes_layout(text) }).await
    }
}
