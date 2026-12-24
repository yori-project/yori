//! Quick actions in the app: the file an editor leaves, and what each
//! surface shows, read from `state`'s `quick_actions` (`items` and
//! `surfaces`).

use crate::person::at_app::AppExpecting as _;
use crate::person::at_app::TheirApp as _;
use anyhow::Result;
use serde_json::json;
use yori_scenario::{Expect, Person};

/// An app person and their quick actions.
pub trait QuickActionSteps {
    /// Their `actions.toml` holds `text`, as an editor or a sync tool leaves
    /// it.
    fn leaves_in_the_actions_file(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// What their `actions.toml` holds.
    fn actions_file(&self) -> Result<String>;

    /// The app has exactly the quick actions with these labels, in order.
    fn sees_quick_actions(&self, labels: &[&str]) -> Expect<'_>;

    /// The list of `surface` (`pane_bar`, `new_tab_menu`, `pin`, `folder` or
    /// `file`) is exactly `placed`, as the file names each.
    fn sees_placed(&self, surface: &'static str, placed: &[&str]) -> Expect<'_>;

    /// The app says something is wrong, beginning with `problem`.
    fn sees_the_problem(&self, problem: &str) -> Expect<'_>;
}

impl QuickActionSteps for Person {
    async fn leaves_in_the_actions_file(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step("leaves actions.toml changed".into(), async { app.writes_actions(text) }).await
    }

    fn actions_file(&self) -> Result<String> {
        self.app()?.actions()
    }

    fn sees_quick_actions(&self, labels: &[&str]) -> Expect<'_> {
        let wanted: Vec<String> = labels.iter().map(ToString::to_string).collect();
        self.app_expect(format!("sees the quick actions {labels:?}"), move |s| {
            let items = s["quick_actions"]["items"].as_array()?;
            (items.iter().map(|i| i["label"].as_str().unwrap_or_default()).eq(wanted.iter())).then_some(())
        })
    }

    fn sees_placed(&self, surface: &'static str, placed: &[&str]) -> Expect<'_> {
        let wanted = json!(placed);
        self.app_expect(format!("sees {placed:?} on {surface}"), move |s| {
            (s["quick_actions"]["surfaces"][surface] == wanted).then_some(())
        })
    }

    fn sees_the_problem(&self, problem: &str) -> Expect<'_> {
        let wanted = problem.to_string();
        self.app_expect(format!("sees the problem {problem:?}"), move |s| {
            let problems = s["problems"].as_array()?;
            problems.iter().any(|p| p.as_str().is_some_and(|p| p.starts_with(&wanted))).then_some(())
        })
    }
}
