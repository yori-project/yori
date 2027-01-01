//! A layout copied into the app's own config folder.
use super::at_app::TheirApp as _;
use anyhow::Result;
use yori_scenario::Person;

/// What someone installing a layout does.
pub trait LayoutLookSteps {
    /// Stop the next reader before it opens any files.
    fn block_font_reader(&self) -> impl Future<Output = Result<()>> + Send;
    /// Advance the blocked request to its deadline.
    fn expire_font_reader(&self) -> impl Future<Output = Result<()>> + Send;
    /// Let the reader complete, even if the window already gave up.
    fn release_font_reader(&self) -> impl Future<Output = Result<()>> + Send;
    /// Sent resizes and the daemon's size events in a single-terminal window.
    fn resize_counts(&self) -> impl Future<Output = Result<(u64, u64)>> + Send;
    /// Read the current frame after its pictures are ready.
    fn layout_frame(&self) -> impl Future<Output = Result<Vec<u8>>> + Send;
    /// Copy the four terminal styles into a layout.
    fn copies_layout_fonts(&self, layout: &str) -> impl Future<Output = Result<()>> + Send;
    /// Copy a picture into the hills layout folder.
    fn copies_layout_picture(&self, picture: &[u8]) -> impl Future<Output = Result<()>> + Send;
}

impl LayoutLookSteps for Person {
    async fn block_font_reader(&self) -> Result<()> {
        self.app()?.input(serde_json::json!([{"type":"window","action":"hold-fonts"}])).await
    }
    async fn expire_font_reader(&self) -> Result<()> {
        self.app()?.input(serde_json::json!([{"type":"window","action":"expire-fonts"}])).await
    }
    async fn release_font_reader(&self) -> Result<()> {
        self.app()?.input(serde_json::json!([{"type":"window","action":"release-fonts"}])).await
    }
    async fn resize_counts(&self) -> Result<(u64, u64)> {
        let state = self.app()?.state().await?;
        let sent = state["perf"]["resizes_sent"].as_u64().ok_or_else(|| anyhow::anyhow!("no resize count"))?;
        let heard = state["panes"][0]["size_events"].as_u64().ok_or_else(|| anyhow::anyhow!("no daemon size count"))?;
        Ok((sent, heard))
    }
    async fn layout_frame(&self) -> Result<Vec<u8>> {
        let reply = self.app()?.ask(serde_json::json!({"cmd":"shot"})).await?;
        let path = reply["path"].as_str().ok_or_else(|| anyhow::anyhow!("no path in shot reply"))?;
        Ok(std::fs::read(path)?)
    }
    async fn copies_layout_fonts(&self, layout: &str) -> Result<()> {
        self.app()?.writes_layout_fonts(layout)
    }
    async fn copies_layout_picture(&self, picture: &[u8]) -> Result<()> {
        let app = self.app()?;
        self.step("copies a layout picture".to_string(), async { app.writes_layout_picture(picture) }).await
    }
}
