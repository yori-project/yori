//! The worktrees tab as an app person comes back to it: the tab asks its
//! machine when the window gains focus, never on a timer.

use crate::person::at_app::TheirApp as _;
use anyhow::anyhow;
use yori_scenario::{Expect, Person, poll, secs};

/// An app person and the worktrees tab.
pub trait WorktreeSteps {
    /// At the app: they come back to its window (it loses the focus and
    /// gains it) again and again until its state says `check`. The
    /// worktrees tab asks its machine when the window gains focus, never
    /// on a timer, and a repository made since the daemon's
    /// last search shows only after its next, which an ask starts.
    fn comes_back_until_they(
        &self,
        what: &str,
        check: impl Fn(&serde_json::Value) -> bool + Send + Sync + 'static,
    ) -> Expect<'_>;
}

impl WorktreeSteps for Person {
    fn comes_back_until_they(
        &self,
        what: &str,
        check: impl Fn(&serde_json::Value) -> bool + Send + Sync + 'static,
    ) -> Expect<'_> {
        let what = format!("comes back to the window until they {what}");
        Expect::new(self.steps().clone(), self.name(), what.clone(), move |within| async move {
            let app = self.app()?;
            let focus = |focused: bool| serde_json::json!([{"type": "focus", "focused": focused}]);
            let look = || async {
                app.input(focus(false)).await.map_err(|e| format!("{e:#}"))?;
                app.input(focus(true)).await.map_err(|e| format!("{e:#}"))?;
                // The list this focus asked for, read: then what it shows.
                let read = app.until(within, |s| (s["worktrees"]["reading"] == false).then(|| check(s))).await?;
                read.then_some(()).ok_or_else(|| "the list was read again, and still doesn't show it".to_string())
            };
            let shown = poll(within, look).await;
            shown.map_err(|last| anyhow!("expected: {self} {what}\nstill not so after {}: {last}", secs(within)))
        })
    }
}
