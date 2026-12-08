//! Clicks the steps share: on something by its label, on a tab, and on a
//! rectangle once it has stopped moving.

use super::app_state::sidebar_drawn;
use crate::app::App;
use anyhow::{Result, anyhow, bail};
use serde_json::Value;
use yori_automation::state;

/// Click what is labelled `label` once it has settled where it's drawn.
pub(super) async fn click_labelled(app: &App, label: &str) -> Result<()> {
    let find = |s: &Value| state::button(s, label).map(|b| b["rect"].clone());
    let s = app.state().await?;
    let Some(rect) = find(&s) else {
        bail!("there is no {label:?} to click; the buttons are: {:?}", state::labels(&s));
    };
    let rect = settled(app, rect, find).await?.ok_or_else(|| anyhow!("{label:?} went before it could be clicked"))?;
    app.click(&rect).await
}

/// Show the first tab `which` picks (`tab.select-<n>`, its place in the
/// strip, the ninth at most), and wait until it is shown.
pub(super) async fn selects_tab(app: &App, which: impl Fn(&Value) -> bool) -> Result<()> {
    let s = app.state().await?;
    let tabs = s["tabs"].as_array().cloned().unwrap_or_default();
    let Some(i) = tabs.iter().position(&which) else { bail!("no such tab: the tabs are {}", s["tabs"]) };
    if i >= 9 {
        bail!("that tab is the {}th: only the first 9 are selected by number", i + 1);
    }
    if tabs[i]["shown"] != true {
        app.run(&format!("tab.select-{}", i + 1), &[]).await?;
    }
    let id = tabs[i]["id"].clone();
    app.until(yori_scenario::CHECK_TIMEOUT, |s| {
        s["tabs"].as_array()?.iter().any(|t| t["id"] == id && t["shown"] == true).then_some(())
    })
    .await
    .map_err(|seen| anyhow!("the tab wasn't shown\n{seen}"))
}

/// Where something is now, from `rect` (where the last state had it), the
/// same in two states in a row, as `find` reads it from a state (`None`
/// once it has gone), in a state whose sidebar is drawn as listed
/// ([`sidebar_drawn`]): a row that moved meanwhile (a list the app just
/// heard, the laptop's own session listed above another machine's) is
/// never clicked where it was, which would click what is there now. At
/// most a second: then wherever it is.
pub(super) async fn settled(
    app: &App,
    mut rect: Value,
    find: impl Fn(&Value) -> Option<Value>,
) -> Result<Option<Value>> {
    for _ in 0..40 {
        let s = app.state().await?;
        let Some(again) = find(&s) else { return Ok(None) };
        if again == rect && sidebar_drawn(&s) {
            break;
        }
        rect = again;
        tokio::time::sleep(crate::app::POLL).await;
    }
    Ok(Some(rect))
}
