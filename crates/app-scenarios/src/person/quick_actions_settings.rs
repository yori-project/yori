//! Settings → Quick actions in the app: its panel scrolled, and quick actions
//! dragged between the list, its groups and the panel.

use crate::person::at_app::{AppSteps as _, TheirApp as _};
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use yori_automation::state;
use yori_scenario::{CHECK_TIMEOUT, Person};

/// The part of a button something is let go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Its top edge: before it.
    Top,
    /// Its middle: the button itself.
    Middle,
    /// Its bottom edge: after it.
    Bottom,
}

/// Where the pointer is held down.
#[derive(Debug, Clone, Copy)]
pub struct Held {
    x: f64,
    y: f64,
}

/// An app person in Settings → Quick actions.
pub trait QuickActionSettingsSteps {
    /// Scroll the panel beside the list until the button `label` in it is in
    /// view.
    fn scrolls_the_panel_to(&self, label: &str) -> impl Future<Output = Result<()>> + Send;

    /// Hold the button `label` and take it over the `part` of the button
    /// `onto`, where the app says that letting it go does `says`. Where they
    /// hold it then.
    fn drags_over(&self, label: &str, onto: &str, part: Part, says: &str) -> impl Future<Output = Result<Held>> + Send;

    /// Let go of the pointer where they hold it.
    fn lets_go(&self, held: Held) -> impl Future<Output = Result<()>> + Send;

    /// Undo what they last did, by the keys of this system.
    fn undoes(&self) -> impl Future<Output = Result<()>> + Send;

    /// `drags_over`, and let go there.
    fn drops_on(&self, label: &str, onto: &str, part: Part, says: &str) -> impl Future<Output = Result<()>> + Send;
}

/// The middle of `rect` across, and `part` of it down.
fn point(rect: &Value, part: Part) -> Result<(f64, f64)> {
    let side = |key: &str| rect[key].as_f64().ok_or_else(|| anyhow!("no place: {rect}"));
    let down = match part {
        Part::Top => 0.1,
        Part::Middle => 0.5,
        Part::Bottom => 0.9,
    };
    Ok((side("x")? + side("width")? / 2.0, side("y")? + side("height")? * down))
}

/// The wheel over the panel, under its close button `close`, towards what is at
/// `wanted`.
fn wheel_towards(wanted: &Value, close: &Value) -> Result<Value> {
    let ((x, y), (_, wanted)) = (point(close, Part::Bottom)?, point(wanted, Part::Middle)?);
    let rows = if wanted < y + 40.0 { -3 } else { 3 };
    Ok(json!({"type": "scroll", "x": x, "y": y + 40.0, "rows": rows}))
}

impl QuickActionSettingsSteps for Person {
    async fn scrolls_the_panel_to(&self, label: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("scrolls the panel to {label:?}"), async {
            for _ in 0..20 {
                let find = |s: &Value| {
                    let close = state::button(s, "Close the panel")?["rect"].clone();
                    Some((state::button(s, label)?["rect"].clone(), close))
                };
                let found = app.until(CHECK_TIMEOUT, find).await;
                let (rect, close) = found.map_err(|seen| anyhow!("no {label:?} in a panel\n{seen}"))?;
                if rect["height"].as_f64().is_some_and(|h| h >= 18.0) {
                    return Ok(());
                }
                app.input(json!([wheel_towards(&rect, &close)?])).await?;
            }
            bail!("{label:?} didn't come into view")
        })
        .await
    }

    async fn drags_over(&self, label: &str, onto: &str, part: Part, says: &str) -> Result<Held> {
        let app = self.app()?;
        self.step(format!("drags {label:?} over the {part:?} of {onto:?}: {says:?}"), async {
            let both =
                |s: &Value| Some((state::button(s, label)?["rect"].clone(), state::button(s, onto)?["rect"].clone()));
            let found = app.until(CHECK_TIMEOUT, both).await;
            let (from, to) = found.map_err(|seen| anyhow!("no {label:?} and {onto:?}\n{seen}"))?;
            let (from, to) = (point(&from, Part::Middle)?, point(&to, part)?);
            app.input(json!([
                {"type": "pointer", "action": "down", "x": from.0, "y": from.1},
                {"type": "pointer", "action": "move", "x": (from.0 + to.0) / 2.0, "y": (from.1 + to.1) / 2.0},
                {"type": "pointer", "action": "move", "x": to.0, "y": to.1},
            ]))
            .await?;
            let held = app.until(CHECK_TIMEOUT, |s| (s["drag"]["says"] == says).then_some(())).await;
            held.map_err(|seen| anyhow!("the drag doesn't say {says:?}\n{seen}"))?;
            Ok(Held { x: to.0, y: to.1 })
        })
        .await
    }

    async fn lets_go(&self, held: Held) -> Result<()> {
        let app = self.app()?;
        let up = json!([{"type": "pointer", "action": "up", "x": held.x, "y": held.y}]);
        self.step("lets go".into(), async { app.input(up).await }).await
    }

    async fn undoes(&self) -> Result<()> {
        self.presses(if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" }).await
    }

    async fn drops_on(&self, label: &str, onto: &str, part: Part, says: &str) -> Result<()> {
        let held = self.drags_over(label, onto, part, says).await?;
        self.lets_go(held).await
    }
}
