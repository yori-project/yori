//! Git from the pane bar: switching branch, staging a hunk and committing.

use super::app_state::pane_of;
use crate::person::at_app::AppSteps as _;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::terminal_steps::InTheAppsPanes as _;
use anyhow::{Result, anyhow, bail};
use std::time::Duration;
use yori_scenario::Person;
use yori_scenario::Terminal;

/// An app person using git from the pane bar.
pub trait PaneBarGitSteps {
    /// Switch the repository `t` is in to `branch`, from its pane bar (`git.switch-branch`).
    /// Its bar must show a branch first: the repository has been read.
    fn switches_branch(&self, t: &Terminal, branch: &str) -> impl Future<Output = Result<()>> + Send;

    /// Stage hunk `n` (from 1) of `path` in the changes view
    /// (`changes.stage-hunk`), once the view lists it not staged
    /// with that many hunks.
    fn stages_hunk(&self, path: &str, n: usize) -> impl Future<Output = Result<()>> + Send;

    /// Commit what is staged with `message` (`changes.commit`),
    /// and see it committed (the view says so once git has).
    fn commits(&self, message: &str) -> impl Future<Output = Result<()>> + Send;
}

impl PaneBarGitSteps for Person {
    async fn switches_branch(&self, t: &Terminal, branch: &str) -> Result<()> {
        let app = self.app()?;
        app.until(yori_scenario::CHECK_TIMEOUT, |s| pane_of(s, t)?["bar"]["branch"].as_str().map(|_| ()))
            .await
            .map_err(|seen| anyhow!("{t}'s bar shows no branch to switch from\n{seen}"))?;
        self.focuses(app, t).await?;
        self.does("git.switch-branch", &[branch]).await
    }

    async fn stages_hunk(&self, path: &str, n: usize) -> Result<()> {
        let app = self.app()?;
        app.until(yori_scenario::CHECK_TIMEOUT, |s| {
            let files = s["changes"]["files"].as_array()?;
            files
                .iter()
                .find(|f| {
                    f["path"] == path && f["staged"] == false && f["hunks"].as_u64().is_some_and(|h| h >= n as u64)
                })
                .map(|_| ())
        })
        .await
        .map_err(|seen| anyhow!("the changes view doesn't list {path} with {n} hunks not staged\n{seen}"))?;
        self.does("changes.stage-hunk", &[path, &n.to_string()]).await
    }

    async fn commits(&self, message: &str) -> Result<()> {
        self.does("changes.commit", &[message]).await?;
        let app = self.app()?;
        let said = app
            .until(Duration::from_secs(70), |s| {
                let c = &s["changes"];
                (c["busy"] == false).then(|| c["said"].clone()).filter(|s| !s.is_null())
            })
            .await
            .map_err(|seen| anyhow!("the commit didn't finish\n{seen}"))?;
        if said["ok"] != true {
            bail!("the commit failed: {}", said["text"]);
        }
        Ok(())
    }
}
