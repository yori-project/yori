//! Tabs and panes as the app shows them: the strip's groups and layouts, a
//! pane's bar, going to a pane or a viewer, closing a pane, and leaving a
//! shared session.

use super::app_state::{pane_of, session_row, sessions, tabs_of_group};
use super::clicking::selects_tab;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::expectations::AppExpecting as _;
use crate::person::at_app::terminal_steps::InTheAppsPanes as _;
use anyhow::{Result, anyhow, bail};
use yori_automation::state;
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

/// An app person and tabs and panes: the strip's groups, a pane's bar,
/// viewers, closing a pane and leaving a shared session.
pub trait TabSteps {
    /// Leave `t`'s session, shared with them, for good: "Leave…" on its row
    /// under "Shared with you" (`session.leave <machine> <session>`), then
    /// the question's "Leave".
    fn leaves_shared(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;

    /// The strip has `tabs` tabs in the group labelled `label`
    /// (`tabs[].group`: `session`, `machine` (its `id`), `label`).
    fn sees_tab_group(&self, label: &str, tabs: usize) -> Expect<'_>;

    /// The strip's group labelled `label` has exactly the tabs `layout`
    /// says, in order, each its panes' terminals in its tree's order:
    /// `[api/1, api/2] [api/3]` (`tabs[].panes`, `panes[].session_name`
    /// and `name`).
    fn sees_tabs(&self, label: &str, layout: &str) -> Expect<'_>;

    /// The bar of the pane that shows `t` says `branch` and the diff
    /// `(added, removed)`, or neither (`None`) (`panes[].bar`: `branch`,
    /// `diff` `{added, removed, text}`).
    fn sees_pane_bar(&self, t: &Terminal, branch: Option<&str>, diff: Option<(u64, u64)>) -> Expect<'_>;

    /// They go to the tab that has the pane of `t` (`tab.select-<n>`), and
    /// focus that pane.
    fn goes_to_the_pane_of(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;

    /// They go to the viewer tab of `file` (its name) (`tab.select-<n>`).
    fn goes_to_the_viewer_of(&self, file: &str) -> impl Future<Output = Result<()>> + Send;

    /// They close the pane of `t` (`pane.close`, focused first).
    fn closes_the_pane_in_the_app(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;

    /// The bar of the pane that shows `t` says `words` for a while, as a
    /// refused edit's does (`panes[].refused`).
    fn sees_the_pane_say(&self, t: &Terminal, words: &str) -> Expect<'_>;

    /// No pane of their app's window shows `t`.
    fn sees_no_app_pane_of(&self, t: &Terminal) -> Expect<'_>;
}

impl TabSteps for Person {
    async fn leaves_shared(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("leaves {} on {}, shared with them", t.session(), t.machine()), async {
            let s = app.state().await?;
            let Some(row) = session_row(&s, t) else {
                bail!("the sidebar doesn't list {}; it lists {}", t.session(), sessions(&s));
            };
            let id = row["id"].as_str().ok_or_else(|| anyhow!("{}'s row has no id", t.session()))?.to_string();
            app.run("session.leave", &[t.machine(), id.as_str()]).await?;
            let s = app
                .until(yori_scenario::CHECK_TIMEOUT, |s| state::button(s, "Leave").map(|b| b["rect"].clone()))
                .await
                .map_err(|seen| anyhow!("nothing asked whether to leave\n{seen}"))?;
            app.click(&s).await
        })
        .await
    }

    fn sees_tab_group(&self, label: &str, tabs: usize) -> Expect<'_> {
        let label = label.to_string();
        self.drawn_expect(format!("sees {tabs} tabs grouped as {label:?}"), "tabs[].group", move |s| {
            let n = s["tabs"].as_array()?.iter().filter(|t| t["group"]["label"] == label.as_str()).count();
            (n == tabs).then_some(())
        })
    }

    fn sees_tabs(&self, label: &str, layout: &str) -> Expect<'_> {
        let (label, want) = (label.to_string(), layout.to_string());
        self.drawn_expect(format!("sees {label} laid out as {want}"), "tabs[].panes", move |s| {
            (tabs_of_group(s, &label) == want).then_some(())
        })
    }

    fn sees_pane_bar(&self, t: &Terminal, branch: Option<&str>, diff: Option<(u64, u64)>) -> Expect<'_> {
        let (t, branch) = (t.clone(), branch.map(str::to_string));
        let what = match (&branch, diff) {
            (Some(b), Some((a, r))) => format!("sees {b}, +{a} −{r} on the bar of {t}"),
            (Some(b), None) => format!("sees {b} and no diff on the bar of {t}"),
            _ => format!("sees no branch or diff on the bar of {t}"),
        };
        self.drawn_expect(what, "panes[].bar", move |s| {
            let bar = &pane_of(s, &t)?["bar"];
            let shown_diff = match (bar["diff"]["added"].as_u64(), bar["diff"]["removed"].as_u64()) {
                (Some(a), Some(r)) => Some((a, r)),
                _ => None,
            };
            (bar.is_object() && bar["branch"].as_str() == branch.as_deref() && shown_diff == diff).then_some(())
        })
    }

    async fn goes_to_the_pane_of(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("goes to the pane of {t}"), async {
            let s = app.state().await?;
            let pane = pane_of(&s, t).ok_or_else(|| anyhow!("no pane of {self}'s shows {t}"))?;
            let tab = pane["tab"].clone();
            selects_tab(app, |t| t["id"] == tab).await?;
            self.focuses(app, t).await
        })
        .await
    }

    async fn goes_to_the_viewer_of(&self, file: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("goes to the viewer tab of {file}"), async {
            selects_tab(app, |t| t["kind"] == "viewer" && t["title"].as_str().is_some_and(|n| n.contains(file))).await
        })
        .await
    }

    async fn closes_the_pane_in_the_app(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("closes the pane of {t}"), async {
            self.focuses(app, t).await?;
            app.run("pane.close", &[]).await?;
            app.until(yori_scenario::CHECK_TIMEOUT, |s| pane_of(s, t).is_none().then_some(()))
                .await
                .map_err(|seen| anyhow!("the pane of {t} is still there\n{seen}"))
        })
        .await
    }

    fn sees_the_pane_say(&self, t: &Terminal, words: &str) -> Expect<'_> {
        let (t, words) = (t.clone(), words.to_string());
        self.app_expect(format!("sees {words:?} on the bar of {t}"), move |s| {
            pane_of(s, &t).filter(|p| p["refused"] == words.as_str()).map(|_| ())
        })
    }

    fn sees_no_app_pane_of(&self, t: &Terminal) -> Expect<'_> {
        let t = t.clone();
        self.app_expect(format!("sees no pane of {t}"), move |s| pane_of(s, &t).is_none().then_some(()))
    }
}
