//! Pinning a machine's folders in the app and dragging one pin onto another.

use super::app_state::{has_field, pin_row};
use super::clicking::settled;
use crate::person::at_app::AppSteps as _;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use yori_scenario::Machine;
use yori_scenario::Person;

/// Pinning in the app, as every person pins (the app's
/// [`AddedClient`](yori_scenario::AddedClient)).
pub(crate) trait AppPinning {
    /// Pin `folder` (relative to its home) of `machine` (`pin.add`).
    async fn app_pins(&self, machine: &Machine, folder: &str) -> Result<()>;

    /// Drag the pin of `from` onto the pin of `onto`, both on `machine`,
    /// making a group (`sidebar.pins[]`: `machine`, `folder`, `group`,
    /// `group_id`, `tabs`, `rect`; `sidebar.pin_drag`). As a person
    /// does: picked up where it is once the sidebar has settled, let go
    /// only once the drag would join `onto` (its outline), following it if
    /// a row listed meanwhile moved it (the laptop's own session, listed
    /// above: S-056's flake, a drop let go over a machine's row), and done
    /// once the group of the two is shown.
    async fn app_drags_pin_onto(&self, machine: &Machine, from: &str, onto: &str) -> Result<()>;
}

impl AppPinning for Person {
    async fn app_pins(&self, machine: &Machine, folder: &str) -> Result<()> {
        self.does("pin.add", &[machine.name(), folder]).await
    }

    async fn app_drags_pin_onto(&self, machine: &Machine, from: &str, onto: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("drags the pin {from} onto {onto} on {}", machine.name()), async {
            let s = app.state().await?;
            if !has_field(&s, "sidebar.pins") {
                bail!("the app's state has no `sidebar.pins` yet");
            }
            let pin = |s: &Value, folder: &str| pin_row(s, machine.name(), folder).cloned();
            let rect = |s: &Value, folder: &str| pin(s, folder).map(|p| p["rect"].clone());
            let (Some(a), Some(b)) = (pin(&s, from), pin(&s, onto)) else {
                bail!("{} has no pins {from} and {onto}: {}", machine.name(), s["sidebar"]["pins"]);
            };
            let (from_id, onto_id) = (a["id"].clone(), b["id"].clone());
            let gone = |folder: &str| anyhow!("the pin {folder} went before it could be dragged");
            let a = settled(app, a["rect"].clone(), |s| rect(s, from)).await?.ok_or_else(|| gone(from))?;
            let b = settled(app, b["rect"].clone(), |s| rect(s, onto)).await?.ok_or_else(|| gone(onto))?;
            let centre =
                |r: &Value| yori_automation::centre(r).ok_or_else(|| anyhow!("a pin's rectangle isn't one: {r}"));
            let ((x0, y0), (mut x, mut y)) = (centre(&a)?, centre(&b)?);
            app.input(json!([
                {"type": "pointer", "action": "down", "x": x0, "y": y0},
                {"type": "pointer", "action": "move", "x": (x0 + x) / 2.0, "y": (y0 + y) / 2.0},
                {"type": "pointer", "action": "move", "x": x, "y": y},
            ]))
            .await?;
            let mut over = false;
            for _ in 0..40 {
                let s = app.state().await?;
                let drag = &s["sidebar"]["pin_drag"];
                if drag["pin"] != from_id {
                    bail!("{self} pressed on the pin {from}, but isn't dragging it: the app shows the drag {drag}");
                }
                if drag["over"] == onto_id {
                    over = true;
                    break;
                }
                // Moved under the pointer: after it, to where it is drawn now.
                if let Some(now) = rect(&s, onto).as_ref().map(centre).transpose()?
                    && now != (x, y)
                {
                    (x, y) = now;
                    app.input(json!([{"type": "pointer", "action": "move", "x": x, "y": y}])).await?;
                }
                tokio::time::sleep(crate::app::POLL).await;
            }
            if !over {
                bail!(
                    "{self} dragged the pin {from}, but it never came over {onto} to let go: {}",
                    s["sidebar"]["pins"]
                );
            }
            app.input(json!([{"type": "pointer", "action": "up", "x": x, "y": y}])).await?;
            app.until(yori_scenario::CHECK_TIMEOUT, |s| {
                let (a, b) = (pin(s, from)?, pin(s, onto)?);
                (a["group_id"].is_string() && a["group_id"] == b["group_id"]).then_some(())
            })
            .await
            .map_err(|seen| {
                anyhow!("{self} let go of the pin {from} over {onto}, but no group of the two is shown\n{seen}")
            })
        })
        .await
    }
}
