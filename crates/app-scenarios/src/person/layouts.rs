//! A person's layouts, changed in their editor and in the window.

use super::at_app::{AppExpecting as _, TheirApp as _, pane_of};
use anyhow::{Context as _, Result};
use serde_json::{Value, json};
use yori_scenario::{Expect, Person, Terminal};

/// One driving pane after its frame and resize have both been sent.
pub struct DrivingPane {
    /// Stable pane and terminal identities.
    pub identity: (String, String),
    /// Number of connections completed by this pane.
    pub attachments: u64,
    /// Number of resizes handed to the daemon.
    pub sent: u64,
    /// Terminal dimensions in columns and rows, also seen by watchers.
    pub size: (u64, u64),
}

/// Steps for a person arranging their windows.
pub trait LayoutSteps {
    /// Read the file the editor installed.
    fn layout_text(&self, name: &str) -> Result<String>;
    /// Rows in the first pane after its terminal has caught up.
    fn terminal_rows(&self) -> Expect<'_, u64>;
    /// The tabs in strip order, independent of which has the focus.
    fn open_tabs(&self) -> impl Future<Output = Result<Vec<String>>> + Send;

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

    /// Consecutive complete lines from the running counter after the last observation.
    fn sees_counter(&self, terminal: &Terminal, after: u64) -> Expect<'_, Vec<u64>>;

    /// A watcher's pane can be smaller than the driving terminal.
    fn watching_attachments(&self, terminal: &Terminal, size: (u64, u64)) -> Expect<'_, u64>;

    /// The pane, its terminal, attachment count and resizes sent once
    /// the terminal has caught up with this window.
    fn sees_size_settle(&self, terminal: &Terminal, minimum_sent: u64) -> Expect<'_, DrivingPane>;
}

impl LayoutSteps for Person {
    fn layout_text(&self, name: &str) -> Result<String> {
        self.app()?.layout_text(name)
    }
    fn terminal_rows(&self) -> Expect<'_, u64> {
        self.app_expect("sees the terminal fill its pane".into(), |s| {
            let pane = &s["panes"][0];
            pane["size"]["rows"].as_u64().filter(|rows| pane["cells"]["rows"] == *rows)
        })
    }
    async fn open_tabs(&self) -> Result<Vec<String>> {
        let state = self.app()?.state().await?;
        let tabs = state["tabs"].as_array().ok_or_else(|| anyhow::anyhow!("no tab list"))?;
        tabs.iter()
            .map(|tab| tab["id"].as_str().map(str::to_owned).ok_or_else(|| anyhow::anyhow!("no tab id")))
            .collect()
    }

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

    fn sees_counter(&self, terminal: &Terminal, after: u64) -> Expect<'_, Vec<u64>> {
        let terminal = terminal.clone();
        self.app_expect(format!("sees the counter advance past {after}"), move |s| {
            let rows = yori_automation::state::screen_rows(pane_of(s, &terminal)?);
            let counter: Vec<u64> = rows
                .iter()
                .filter_map(|row| row.trim().strip_prefix("count-")?.strip_suffix("-end")?.parse().ok())
                .collect();
            counter.last().is_some_and(|n| *n > after).then_some(counter)
        })
    }

    fn watching_attachments(&self, terminal: &Terminal, size: (u64, u64)) -> Expect<'_, u64> {
        let terminal = terminal.clone();
        self.app_expect(format!("watches {terminal}"), move |s| {
            let pane = pane_of(s, &terminal)?;
            (pane["state"] == "running" && pane["driving"] == false && dimensions(pane)? == size)
                .then_some(pane["attachments"].as_u64()?)
        })
    }

    fn sees_size_settle(&self, terminal: &Terminal, minimum_sent: u64) -> Expect<'_, DrivingPane> {
        let terminal = terminal.clone();
        self.app_expect(format!("sees {terminal} at its pane size after at least {minimum_sent} resizes"), move |s| {
            let pane = pane_of(s, &terminal)?;
            // The pane can reflow before the frame actually sends the resize.
            let sent = s["perf"]["resizes_sent"].as_u64()?;
            (sent >= minimum_sent && pane["state"] == "running" && pane["size"] == pane["cells"]).then_some(
                DrivingPane {
                    identity: (pane["id"].as_str()?.into(), pane["terminal"].as_str()?.into()),
                    attachments: pane["attachments"].as_u64()?,
                    sent,
                    size: dimensions(pane)?,
                },
            )
        })
    }
}

fn dimensions(pane: &Value) -> Option<(u64, u64)> {
    Some((pane["size"]["cols"].as_u64()?, pane["size"]["rows"].as_u64()?))
}

fn slot<'a>(state: &'a Value, id: &str) -> Option<&'a Value> {
    state["blocks"].as_array()?.iter().find(|block| block["id"] == id)?.get("slot")
}
