//! A layout copied into the app's own config folder.
use super::at_app::TheirApp as _;
use anyhow::Result;
use yori_scenario::Person;

/// What someone installing a layout does.
pub trait LayoutLookSteps {
    /// Copy a layout with this picture in its folder.
    fn copies_picture_layout(&self, picture: &[u8]) -> impl Future<Output = Result<()>> + Send;
}

impl LayoutLookSteps for Person {
    async fn copies_picture_layout(&self, picture: &[u8]) -> Result<()> {
        let app = self.app()?;
        self.step("copies a layout with a picture".to_string(), async { app.writes_picture_layout(picture) }).await
    }
}
