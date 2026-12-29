//! A person's layouts, changed in their editor and in the window.

use super::at_app::{AppExpecting as _, TheirApp as _, pane_of};
use anyhow::{Context as _, Result};
use serde_json::{Value, json};
use yori_scenario::{Expect, Person, Terminal};

/// Steps for a person arranging their windows.
pub trait LayoutSteps {
    /// Save a layout and wait for its name to be listed.
    fn saves_layout(&self, name: &str, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// The current window shows this layout.
    fn sees_window_layout(&self, name: &str) -> Expect<'_>;

    /// The current window's id.
    fn current_window(&self) -> Expect<'_, String>;

    /// The width of a block that has room.
    fn block_width(&self, id: &str) -> Expect<'_, f64>;

    /// Drag the right edge of a block from its measured position.
    fn widens_block(&self, id: &str, by: f64) -> impl Future<Output = Result<f64>> + Send;

    /// The pane, its terminal and how many resizes the app has sent once
    /// the terminal has caught up with this window.
    fn sees_size_settle(&self, terminal: &Terminal) -> Expect<'_, (String, String, u64)>;
}

impl LayoutSteps for Person {
    async fn saves_layout(&self, name: &str, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("saves layout {name}"), async { app.write_layout(name, text) }).await?;
        self.app_expect(format!("sees layout {name} listed"), |s| {
            s["window"]["layout"]["names"].as_array()?.iter().any(|n| n == name).then_some(())
        })
        .await
    }

    fn sees_window_layout(&self, name: &str) -> Expect<'_> {
        let name = name.to_string();
        self.app_expect(format!("sees the {name} layout"), move |s| {
            (s["window"]["layout"]["showing"] == name).then_some(())
        })
    }

    fn current_window(&self) -> Expect<'_, String> {
        self.app_expect("sees the current window".into(), |s| Some(s["window"]["id"].as_str()?.into()))
    }

    fn block_width(&self, id: &str) -> Expect<'_, f64> {
        let id = id.to_string();
        self.app_expect(format!("measures {id}"), move |s| slot(s, &id)?["width"].as_f64())
    }

    async fn widens_block(&self, id: &str, by: f64) -> Result<f64> {
        let app = self.app()?;
        let before = self.block_width(id).await?;
        self.step(format!("drags {id} wider by {by}"), async {
            let state = app.state().await?;
            let rect = slot(&state, id).context("no block to drag")?;
            let x = rect["x"].as_f64().context("left")? + before;
            let y = rect["y"].as_f64().context("top")? + rect["height"].as_f64().context("height")? / 2.0;
            app.input(json!([
                {"type":"pointer", "action":"down", "x":x, "y":y},
                {"type":"pointer", "action":"move", "x":x+by, "y":y},
                {"type":"pointer", "action":"up", "x":x+by, "y":y}
            ]))
            .await
        })
        .await?;
        self.app_expect(format!("sees {id} wider"), |s| slot(s, id)?["width"].as_f64().filter(|width| *width > before))
            .await
    }

    fn sees_size_settle(&self, terminal: &Terminal) -> Expect<'_, (String, String, u64)> {
        let terminal = terminal.clone();
        self.app_expect(format!("sees {terminal} running at the size of its pane"), move |s| {
            let pane = pane_of(s, &terminal)?;
            (pane["state"] == "running" && pane["size"] == pane["cells"]).then_some((
                pane["id"].as_str()?.into(),
                pane["terminal"].as_str()?.into(),
                s["perf"]["resizes_sent"].as_u64()?,
            ))
        })
    }
}

fn slot<'a>(state: &'a Value, id: &str) -> Option<&'a Value> {
    state["blocks"].as_array()?.iter().find(|block| block["id"] == id)?.get("slot")
}
