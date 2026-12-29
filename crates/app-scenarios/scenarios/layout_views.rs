//! Terminal blocks and tab panes in the same window.
use crate::prelude::*;
use serde_json::Value;

const WORK: &str = r#"{"format":1,"root":{"type":"row","children":[
    {"type":"agents","size":240},{"type":"panes"},{"type":"terminal","size":260}
]}}"#;

/// S-249: one agent in two places has one size.
#[scenario(id = "S-249", tags = ["app"])]
async fn one_agent_in_two_places_has_one_size(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let owner = w.person("lee").owner_on(&laptop).await?;
    let shell = owner.start(&laptop, "work", Program::Shell).await?;
    let app = w.person("lee").on(&laptop).sized(1280, 900).app().await?;
    app.saves_layout(WORK).await?;
    app.opens_app().await?;
    app.opens_session(&shell).await?;
    app.drives(&shell).await?;
    app.types(&shell, "printf '\\033]7501;state=working:app=indexer\\033\\\\'; echo reported-$((6*7))\r").await?;
    app.sees(&shell, "reported-42").await?;
    app.does("layout.switch", &["work"]).await?;
    app.sees_button("Agent indexer on laptop").await?;
    app.clicks("Agent indexer on laptop").await?;
    app.sees_that("the block sets the size", |s| size_follows(s, "block")).await?;
    app.does("pane.next", &[]).await?;
    app.sees_that("the tab sets the size and the block crops", |s| size_follows(s, "tab")).await?;
    app.does("pane.next", &[]).await?;
    app.sees_that("the block sets the size again", |s| size_follows(s, "block")).await
}

fn size_follows(s: &Value, place: &str) -> bool {
    let Some(panes) = s["panes"].as_array() else { return false };
    let Some(block) = panes.iter().find(|p| p["tab"].is_null()) else { return false };
    let Some(tab) =
        panes.iter().find(|p| p["tab"].is_string() && p["terminal"] == block["terminal"] && p["shown"] == true)
    else {
        return false;
    };
    let driver = if place == "tab" { tab } else { block };
    driver["focused"] == true
        && driver["cells"] == driver["size"]
        && block["size"] == tab["size"]
        && block["cropped"] == (place == "tab")
}
