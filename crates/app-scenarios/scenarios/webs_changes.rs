//! The story S-147 and S-148 share: studio's `web` repository, set up by
//! Bob, studio's owner at its command line, who checks what git has file
//! by file; and Alice, in the app on her laptop, at `web`'s changes view.

use super::app::{cd, has_a_repository};
use crate::prelude::*;
use serde_json::Value;
use yori_scenario::Terminal;

/// The author of every commit a story makes at the command line.
const AUTHOR: &str = "export GIT_AUTHOR_NAME=bob GIT_AUTHOR_EMAIL=bob@example.invalid GIT_COMMITTER_NAME=bob \
                      GIT_COMMITTER_EMAIL=bob@example.invalid";

/// `git status --porcelain`, sorted bytewise, each line ended by a comma.
pub(super) const STATUS: &str = "git status --porcelain | LC_ALL=C sort | tr '\\n' ,";

/// Who is in the story, and where.
pub(super) struct Story {
    /// At the app.
    pub alice: Person,
    /// At studio's command line.
    pub bob: Person,
    /// The repository's machine.
    pub studio: Machine,
}

impl Story {
    /// Studio with `web` after `setup` there; Alice at its changes view, read.
    pub async fn begin(w: &mut World, setup: &str) -> Result<Story> {
        let laptop = w.machine("laptop").await?;
        let studio = w.machine("studio").await?;
        w.pairs(&laptop, &studio).await?;
        let bob = w.person("bob").owner_on(&studio).await?;
        let t = bobs_terminal_in_web(&bob, &studio, setup).await?;
        let alice = w.person("alice").on(&laptop).app().await?;
        let story = Story { alice, bob, studio };
        story.alice_opens_webs_changes(&t).await?;
        Ok(story)
    }

    /// Bob runs `script` in studio's `web` with `sh`, and it must work.
    pub async fn bob_runs(&self, script: &str) -> Result<()> {
        bob_runs_in_web(&self.bob, &self.studio, script).await
    }

    /// Bob sees `command`'s output be `expected`; a check that fails
    /// prints what it found to its error output.
    pub async fn bob_sees(&self, command: &str, expected: &str) -> Result<()> {
        let check = format!("a=$({command}); [ \"$a\" = \"{expected}\" ] || {{ printf '%s\\n' \"$a\" >&2; exit 1; }}");
        self.bob_runs(&check).await
    }

    /// Alice is asked `text`, the window's question.
    pub async fn alice_is_asked(&self, text: &str) -> Result<()> {
        let text = text.to_string();
        self.alice.sees_that(&format!("is asked {text:?}"), move |s| s["prompt"]["text"] == text.as_str()).await
    }

    /// Alice's app shows `web`'s changes: her app open, studio reached,
    /// Bob's terminal's session open, and the changes view read.
    async fn alice_opens_webs_changes(&self, t: &Terminal) -> Result<()> {
        let alice = &self.alice;
        alice.opens_app().await?;
        alice.sees_machine(&self.studio, MachineState::Direct).await?;
        alice.opens_session(t).await?;
        // Read by the bar first, as the changes view opens from it; its
        // diff counts depend on each story's files.
        let on_main = |s: &Value| s["panes"].as_array().is_some_and(|p| p.iter().any(|p| p["bar"]["branch"] == "main"));
        alice.sees_that("sees web's bar on main", on_main).await?;
        alice.does("changes.open", &[]).await?;
        alice.sees_that("sees web's changes read", |s| s["changes"]["root"].as_str().is_some()).await
    }
}

/// Bob's `web` after `setup`, and a terminal of his in it.
async fn bobs_terminal_in_web(bob: &Person, studio: &Machine, setup: &str) -> Result<Terminal> {
    has_a_repository(bob, studio, "web").await?;
    bob_runs_in_web(bob, studio, setup).await?;
    let t = bob.start(studio, "web", Program::Shell).await?;
    bob.attach(&t).await?;
    bob.types(&t, &format!("{}\r", cd("\"$HOME/web\""))).await?;
    Ok(t)
}

async fn bob_runs_in_web(bob: &Person, studio: &Machine, script: &str) -> Result<()> {
    let run = bob.runs(studio, &["/bin/sh", "-c", &format!("{AUTHOR} && cd web && {script}")]).await?;
    bob.sees_it_exit_with(&run, 0).await?;
    Ok(())
}

/// The paths `list` (`staged`, `not-staged`, `conflicts`) lists in `state`, sorted.
pub(super) fn listed(s: &Value, list: &str) -> Vec<String> {
    let files = s["changes"]["files"].as_array().cloned().unwrap_or_default();
    let mut paths: Vec<String> =
        files.iter().filter(|f| f["list"] == list).filter_map(|f| f["path"].as_str().map(String::from)).collect();
    paths.sort();
    paths
}

/// Whether Not staged lists `path`.
pub(super) fn not_staged(s: &Value, path: &str) -> bool {
    listed(s, "not-staged").iter().any(|p| p == path)
}

/// The view has finished every change and read since.
pub(super) fn settled(s: &Value) -> bool {
    s["changes"]["busy"] == false && s["changes"]["reading"] == false
}

/// The not-staged `path`'s entry in `state`'s `changes.files`.
pub(super) fn not_staged_file<'a>(s: &'a Value, path: &str) -> Option<&'a Value> {
    s["changes"]["files"].as_array()?.iter().find(|f| f["path"] == path && f["list"] == "not-staged")
}
