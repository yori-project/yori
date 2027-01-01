//! An app person's windows across launches, and going back to an older
//! release of the app and forward again.

use crate::person::at_app::{AppExpecting as _, TheirApp as _};
use anyhow::{Result, anyhow};
use serde_json::Value;
use std::collections::BTreeMap;
use yori_scenario::Expect;
use yori_scenario::Person;

/// Every window by its id: each of its tabs, by the id its session's layout
/// has for it, with how many panes it has.
pub type Windows = BTreeMap<String, BTreeMap<String, usize>>;

/// The windows an app person has, and which app shows them.
pub trait SavedWindowSteps {
    /// Install the last release whose app saved its windows in `layout.json`
    /// alone, for the next time they open it. Unlike the app under test it
    /// has the published collector: usage reports must be off by then.
    fn installs_the_older_app(&self) -> impl Future<Output = Result<()>> + Send;

    /// Install the app under test again, for the next time they open it.
    fn installs_this_app(&self) -> impl Future<Output = Result<()>> + Send;

    /// Let `layout.json` not be written, or `can` be again.
    fn layout_copy_can_be_written(&self, can: bool) -> impl Future<Output = Result<()>> + Send;

    /// The windows open now.
    fn windows(&self) -> impl Future<Output = Result<Windows>> + Send;

    /// Exactly `windows` are open.
    fn sees_windows(&self, windows: &Windows) -> Expect<'_>;
}

impl SavedWindowSteps for Person {
    async fn installs_the_older_app(&self) -> Result<()> {
        let app = self.app()?;
        self.step("goes back to an older Yori".to_string(), app.installs_the_older_app()).await
    }

    async fn installs_this_app(&self) -> Result<()> {
        let app = self.app()?;
        self.step("installs the new Yori again".to_string(), async {
            app.installs_this_app();
            Ok(())
        })
        .await
    }

    async fn layout_copy_can_be_written(&self, can: bool) -> Result<()> {
        let app = self.app()?;
        let what = if can { "layout.json can be written again" } else { "layout.json can't be written" };
        self.step(what.to_string(), async { app.layout_copy_can_be_written(can) }).await
    }

    async fn windows(&self) -> Result<Windows> {
        let state = self.app()?.state().await?;
        windows_in(&state).ok_or_else(|| anyhow!("a tab has no session yet: {}", state["tabs"]))
    }

    fn sees_windows(&self, windows: &Windows) -> Expect<'_> {
        let windows = windows.clone();
        self.app_expect(format!("sees the windows {windows:?}"), move |s| {
            (windows_in(s).as_ref() == Some(&windows)).then_some(())
        })
    }
}

/// The windows in `state`; none while a tab isn't in its session's layout.
fn windows_in(state: &Value) -> Option<Windows> {
    let tabs = state["tabs"].as_array()?;
    let mut windows = Windows::new();
    for window in state["windows"].as_array()? {
        windows.insert(window["id"].as_str()?.to_string(), BTreeMap::new());
    }
    for tab in tabs {
        let panes = tab["panes"].as_array()?.len();
        windows.get_mut(tab["window"].as_str()?)?.insert(tab["structure"].as_str()?.to_string(), panes);
    }
    Some(windows)
}
