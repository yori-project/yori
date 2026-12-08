//! An app person's expectations, each a wait on the app's `state`: what it
//! shows of a terminal and its control, the sidebar, notes, messages, buttons,
//! panes and avatars, a part only a later task draws, and a refused command.

use super::app_state::{has_field, pane_of, session_row};
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow, bail};
use serde_json::Value;
use yori_automation::state;
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

/// An app person's expectations, each a wait on the app's `state`.
pub trait AppExpectations {
    /// Wait until the app's state passes `check`; `what` says it, as a step.
    fn sees_that(&self, what: &str, check: impl Fn(&Value) -> bool + Send + Sync + 'static) -> Expect<'_>;

    /// The sidebar lists `t`'s session.
    fn sees_session_listed(&self, t: &Terminal) -> Expect<'_>;

    /// The pane that shows `t` says `text` (its note: why it isn't live,
    /// what wasn't sent).
    fn sees_note(&self, t: &Terminal, text: &str) -> Expect<'_>;

    /// The window says `text` (its message: what went wrong last).
    fn sees_message(&self, text: &str) -> Expect<'_>;

    /// There is something labelled `label` to click.
    fn sees_button(&self, label: &str) -> Expect<'_>;

    /// What they scrolled back to in the pane of `t` (it isn't at the
    /// bottom) has a row that is exactly `text` (trailing blanks aside).
    fn sees_scrolled_back(&self, t: &Terminal, text: &str) -> Expect<'_>;

    /// Exactly `n` panes are shown.
    fn sees_panes(&self, n: usize) -> Expect<'_>;

    /// The bar of the pane that shows `t` has exactly one avatar named
    /// `name` (`panes[].bar.members[]`: `name`, `initial`, `colour`,
    /// `looking`, `you`, `tooltip`), `looking` at it now
    /// or not when that is given: that avatar.
    fn sees_avatar(&self, t: &Terminal, name: &str, looking: Option<bool>) -> Expect<'_, Value>;

    /// The bar of the pane that shows `t` draws them (`you`), last: their
    /// own avatar.
    fn sees_themselves(&self, t: &Terminal) -> Expect<'_, Value>;

    /// They run `command` and are refused, saying `reason`.
    fn is_refused_doing(&self, command: &str, args: &[&str], reason: &str) -> impl Future<Output = Result<()>> + Send;
}

impl AppExpectations for Person {
    fn sees_that(&self, what: &str, check: impl Fn(&Value) -> bool + Send + Sync + 'static) -> Expect<'_> {
        self.app_expect(what.to_string(), move |s| check(s).then_some(()))
    }

    fn sees_session_listed(&self, t: &Terminal) -> Expect<'_> {
        let t = t.clone();
        self.app_expect(format!("sees {} in the sidebar", t.session()), move |s| session_row(s, &t).map(|_| ()))
    }

    fn sees_note(&self, t: &Terminal, text: &str) -> Expect<'_> {
        let (t, text) = (t.clone(), text.to_string());
        self.app_expect(format!("sees {text:?} said on the pane of {t}"), move |s| {
            pane_of(s, &t).filter(|p| p["note"].as_str().is_some_and(|n| n.contains(&text))).map(|_| ())
        })
    }

    fn sees_message(&self, text: &str) -> Expect<'_> {
        let text = text.to_string();
        self.app_expect(format!("is told {text:?}"), move |s| {
            s["message"].as_str().is_some_and(|m| m.contains(&text)).then_some(())
        })
    }

    fn sees_button(&self, label: &str) -> Expect<'_> {
        let label = label.to_string();
        self.app_expect(format!("sees {label:?}"), move |s| state::button(s, &label).map(|_| ()))
    }

    fn sees_scrolled_back(&self, t: &Terminal, text: &str) -> Expect<'_> {
        let (t, text) = (t.clone(), text.to_string());
        self.app_expect(format!("sees {text:?} scrolled back in {t}"), move |s| {
            let p = pane_of(s, &t)?;
            let drawn = p["drawn"]["rows"].as_array()?;
            (p["scroll"]["at_bottom"] == false
                && drawn.iter().any(|r| r.as_str().is_some_and(|r| r.trim_end() == text)))
            .then_some(())
        })
    }

    fn sees_panes(&self, n: usize) -> Expect<'_> {
        self.app_expect(format!("sees {n} panes"), move |s| (state::shown(s).len() == n).then_some(()))
    }

    fn sees_avatar(&self, t: &Terminal, name: &str, looking: Option<bool>) -> Expect<'_, Value> {
        let (t, name) = (t.clone(), name.to_string());
        let what = match looking {
            Some(true) => format!("sees {name} on the bar of {t}, looking at it"),
            Some(false) => format!("sees {name} on the bar of {t}, away from it"),
            None => format!("sees {name} on the bar of {t}"),
        };
        self.drawn_expect(what, "panes[].bar.more", move |s| {
            let members = pane_of(s, &t)?["bar"]["members"].as_array()?;
            let mut named = members.iter().filter(|m| m["name"] == name.as_str());
            let (one, more) = (named.next()?, named.next());
            (more.is_none() && looking.is_none_or(|l| one["looking"] == l)).then(|| one.clone())
        })
    }

    fn sees_themselves(&self, t: &Terminal) -> Expect<'_, Value> {
        let t = t.clone();
        self.drawn_expect(format!("sees themselves last on the bar of {t}"), "panes[].bar.more", move |s| {
            let members = pane_of(s, &t)?["bar"]["members"].as_array()?;
            let last = members.last()?;
            (last["you"] == true && members.iter().filter(|m| m["you"] == true).count() == 1).then(|| last.clone())
        })
    }

    async fn is_refused_doing(&self, command: &str, args: &[&str], reason: &str) -> Result<()> {
        let app = self.app()?;
        let what = match args {
            [] => format!("does `{command}` and is refused: {reason:?}"),
            args => format!("does `{command} {}` and is refused: {reason:?}", args.join(" ")),
        };
        self.step(what, async {
            match app.run(command, args).await {
                Ok(_) => bail!("`{command}` was done, not refused"),
                Err(e) if format!("{e:#}").contains(reason) => Ok(()),
                Err(e) => bail!("`{command}` was refused otherwise: {e:#}"),
            }
        })
        .await
    }
}

/// Waits on an app person's `state`, and what every person sees as an app
/// person sees it (the app's [`AddedClient`](yori_scenario::AddedClient)).
/// What a later task of part 2 draws (scenarios.md, "App
/// people") is read from the `state` the task adds, and fails at once,
/// saying which task draws it, while the app's state has none of it.
pub(crate) trait AppExpecting {
    fn app_expect<'a, T: Send + 'a>(
        &'a self,
        what: String,
        check: impl Fn(&Value) -> Option<T> + Send + Sync + 'a,
    ) -> Expect<'a, T>;

    /// `text` is on the screen of the pane that shows `t`.
    fn app_sees(&self, t: &Terminal, text: &str) -> Expect<'_>;

    /// They drive `t` in its pane.
    fn app_drives(&self, t: &Terminal) -> Expect<'_>;

    /// A pane shows `t` and someone else (or nobody) drives.
    fn app_is_watching(&self, t: &Terminal) -> Expect<'_>;

    /// The pane that shows `t` says `driver` drives.
    fn app_sees_driver(&self, t: &Terminal, driver: &Person) -> Expect<'_>;

    /// An expectation on what the app draws at `field` (`sidebar.machines`,
    /// `tabs[].group`): it fails at once while the state has no `field`.
    fn drawn_expect<'a, T: Send + 'a>(
        &'a self,
        what: String,
        field: &'static str,
        check: impl Fn(&Value) -> Option<T> + Send + Sync + 'a,
    ) -> Expect<'a, T>;
}

impl AppExpecting for Person {
    fn app_expect<'a, T: Send + 'a>(
        &'a self,
        what: String,
        check: impl Fn(&Value) -> Option<T> + Send + Sync + 'a,
    ) -> Expect<'a, T> {
        Expect::new(self.steps().clone(), self.name(), what.clone(), move |within| async move {
            let app = self.app()?;
            app.until(within, check).await.map_err(|seen| anyhow!("expected: {self} {what}\n{seen}"))
        })
    }

    fn app_sees(&self, t: &Terminal, text: &str) -> Expect<'_> {
        let (t, text) = (t.clone(), text.to_string());
        self.app_expect(format!("sees {text:?} in {t}"), move |s| {
            pane_of(s, &t).filter(|p| state::screen_rows(p).iter().any(|r| r.contains(&text))).map(|_| ())
        })
    }

    fn app_drives(&self, t: &Terminal) -> Expect<'_> {
        let t = t.clone();
        self.app_expect(format!("drives {t}"), move |s| pane_of(s, &t).filter(|p| p["driving"] == true).map(|_| ()))
    }

    fn app_is_watching(&self, t: &Terminal) -> Expect<'_> {
        let t = t.clone();
        self.app_expect(format!("is watching {t}"), move |s| {
            pane_of(s, &t).filter(|p| p["driving"] == false && p["state"] == "running").map(|_| ())
        })
    }

    fn app_sees_driver(&self, t: &Terminal, driver: &Person) -> Expect<'_> {
        let (t, name) = (t.clone(), driver.name().to_string());
        self.app_expect(format!("sees {name} drive {t}"), move |s| {
            pane_of(s, &t).filter(|p| p["driver"] == name.as_str()).map(|_| ())
        })
    }

    fn drawn_expect<'a, T: Send + 'a>(
        &'a self,
        what: String,
        field: &'static str,
        check: impl Fn(&Value) -> Option<T> + Send + Sync + 'a,
    ) -> Expect<'a, T> {
        Expect::new(self.steps().clone(), self.name(), what.clone(), move |within| async move {
            let app = self.app()?;
            if !has_field(&app.state().await?, field) {
                bail!("expected: {self} {what}\nthe app's state has no `{field}` yet");
            }
            app.until(within, check).await.map_err(|seen| anyhow!("expected: {self} {what}\n{seen}"))
        })
    }
}
