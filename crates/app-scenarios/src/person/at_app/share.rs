//! Sharing a session from the app: the share dialog, its key code copied, who
//! has access, answering who joins, and no key code kept.

use super::app_state::pane_of;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::control::AppControlSteps as _;
use crate::person::at_app::expectations::AppExpecting as _;
use anyhow::{Result, anyhow, bail};
use serde_json::Value;
use yori_automation::state;
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::{Machine, Terminal};

// The Share dialog: `share` in `state` (null
// while it's closed), its choices, key code, join question and People
// with access.
/// An app person sharing a session from the app's share dialog.
pub trait ShareSteps {
    /// Open the Share dialog of `t`'s session from the invite button on
    /// the bar of the pane that shows it ("Invite people"), and see it
    /// open for that session.
    fn opens_share(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;

    /// The Share dialog is open for the session called `session`: it
    /// returns what `state` says of it.
    fn sees_the_share_dialog(&self, session: &str) -> Expect<'_, Value>;

    /// The Share dialog shows a key code: it returns the line the
    /// joiner runs, `yori join <code> --at <address>`.
    fn sees_a_key_code(&self) -> Expect<'_, String>;

    /// The Share dialog says "Copied": only once the line is on the
    /// clipboard. It returns the line, as the app put it there.
    fn sees_it_copied(&self) -> Expect<'_, String>;

    /// Someone called `name` has access to the session in the Share
    /// dialog's People with access, as `role` (`editor`, `viewer`,
    /// `owner`), doing `doing` (`here`, `not here`, `driving api/1`: part
    /// of what their row says). It returns their row.
    fn sees_with_access(&self, name: &str, role: &str, doing: &str) -> Expect<'_, Value>;

    /// Nobody called `name` has access to the session, in the Share dialog.
    fn sees_no_access_for(&self, name: &str) -> Expect<'_>;

    /// No file of theirs holds `secret` (a key code, never written down): not
    /// the app's log, nor anything it wrote (`window-state.json`, its caches and
    /// state); and no daemon log of `machines` does either. Checks at once.
    fn keeps_no_key_code(&self, secret: &str, machines: &[&Machine]) -> Result<()>;
}

impl ShareSteps for Person {
    async fn opens_share(&self, t: &Terminal) -> Result<()> {
        let pane = t.clone();
        self.drawn_expect(format!("sees the invite button on the bar of {t}"), "panes[].bar.invite", move |s| {
            pane_of(s, &pane)
                .filter(|p| {
                    p["bar"]["invite"] == true
                        && !p["bar"]["dropped"].as_array().is_some_and(|d| d.iter().any(|d| d == "invite"))
                })
                .map(|_| ())
        })
        .await?;
        self.clicks_on_the_pane(t, "Invite people").await?;
        let session = t.session().to_string();
        self.sees_the_share_dialog(&session).await.map(|_| ())
    }

    fn sees_the_share_dialog(&self, session: &str) -> Expect<'_, Value> {
        let session = session.to_string();
        self.share_expect(format!("sees the Share dialog of {session}"), move |d| {
            (d["session_name"] == session.as_str()).then(|| d.clone())
        })
    }

    fn sees_a_key_code(&self) -> Expect<'_, String> {
        self.share_expect("sees a key code in the Share dialog".into(), |d| {
            d["code"]["line"].as_str().filter(|l| l.starts_with("yori join ")).map(str::to_string)
        })
    }

    fn sees_it_copied(&self) -> Expect<'_, String> {
        self.share_expect("sees the line copied".into(), |d| {
            (d["copied"] == true).then(|| d["code"]["line"].as_str().map(str::to_string)).flatten()
        })
    }

    fn sees_with_access(&self, name: &str, role: &str, doing: &str) -> Expect<'_, Value> {
        let (name, role, doing) = (name.to_string(), role.to_string(), doing.to_string());
        self.share_expect(format!("sees {name} with access as {role}, {doing:?}"), move |d| {
            d["people"]
                .as_array()?
                .iter()
                .find(|p| {
                    p["name"] == name.as_str()
                        && p["role"] == role.as_str()
                        && p["doing"].as_str().is_some_and(|w| w.contains(&doing))
                })
                .cloned()
        })
    }

    fn sees_no_access_for(&self, name: &str) -> Expect<'_> {
        let name = name.to_string();
        self.share_expect(format!("sees no {name} with access"), move |d| {
            d["people"].as_array().is_some_and(|p| !p.iter().any(|p| p["name"] == name.as_str())).then_some(())
        })
    }

    fn keeps_no_key_code(&self, secret: &str, machines: &[&Machine]) -> Result<()> {
        let what = "finds the key code in no log and none of the app's files".to_string();
        let result = (|| {
            if let Ok(app) = self.app() {
                let found = app.files_holding(secret);
                if !found.is_empty() {
                    bail!("{self}'s app's files hold the key code: {found:?}");
                }
            }
            for m in machines {
                let log = std::fs::read_to_string(m.home().join("daemon.log")).unwrap_or_default();
                if log.is_empty() {
                    bail!("{}'s daemon logged nothing at all", m.name());
                }
                if log.contains(secret) {
                    bail!("{}'s daemon log holds the key code", m.name());
                }
            }
            Ok(())
        })();
        self.steps().record_now(self.name(), what, result)
    }
}

/// The share dialog's waits, and answering a join from it (the app's
/// [`AddedClient`](yori_scenario::AddedClient)).
pub(crate) trait Sharing {
    /// An expectation on the Share dialog: it fails at once while the
    /// app's state has no `share`, else waits for `check`
    /// on it, open.
    fn share_expect<'a, T: Send + 'a>(
        &'a self,
        what: String,
        check: impl Fn(&Value) -> Option<T> + Send + Sync + 'a,
    ) -> Expect<'a, T>;

    /// The join question in the Share dialog about `joiner`: once it
    /// shows, "Let in" if it shows `digits` (as the joiner's screen does),
    /// else "Refuse", failing.
    async fn answers_the_join_in_the_app(&self, joiner: &str, digits: &str) -> Result<()>;
}

impl Sharing for Person {
    fn share_expect<'a, T: Send + 'a>(
        &'a self,
        what: String,
        check: impl Fn(&Value) -> Option<T> + Send + Sync + 'a,
    ) -> Expect<'a, T> {
        self.drawn_expect(what, "share", move |s| s["share"].is_object().then(|| check(&s["share"])).flatten())
    }

    async fn answers_the_join_in_the_app(&self, joiner: &str, digits: &str) -> Result<()> {
        let app = self.app()?;
        let asked = app
            .until(yori_scenario::CHECK_TIMEOUT, |s| {
                // Once its buttons take a click (a moment after it shows).
                let q = &s["share"]["question"];
                (q["name"] == joiner && q["answerable"] == true)
                    .then(|| q["digits"].as_str().map(str::to_string))
                    .flatten()
            })
            .await
            .map_err(|seen| anyhow!("{self}'s app didn't ask about {joiner}: {seen}"))?;
        let shown: String = asked.chars().filter(char::is_ascii_digit).collect();
        let yes = shown == digits;
        let label = if yes { "Let in" } else { "Refuse" };
        let s = app.state().await?;
        let Some(b) = state::button(&s, label) else {
            bail!("the join question has no {label:?}; the buttons are: {:?}", state::labels(&s));
        };
        app.click(&b["rect"]).await?;
        if !yes {
            bail!("{self}'s app showed {shown} and {joiner}'s screen {digits}: {self} refused");
        }
        Ok(())
    }
}
