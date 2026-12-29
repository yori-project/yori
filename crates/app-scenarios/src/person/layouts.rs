//! Layouts in the app person's own config folder.
use super::at_app::TheirApp as _;
use anyhow::Result;
use yori_scenario::Person;

/// A layout the person wrote.
pub trait LayoutSteps {
    /// Save a layout called work.
    fn saves_layout(&self, text: &str) -> impl Future<Output = Result<()>> + Send;
}

impl LayoutSteps for Person {
    async fn saves_layout(&self, text: &str) -> Result<()> {
        self.step("saves the work layout".into(), async { self.app()?.writes_layout(text) }).await
    }
}
