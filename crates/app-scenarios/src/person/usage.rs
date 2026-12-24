//! The anonymous usage report (S-183, S-184): an app person whose app
//! reports to the run's stand-in collector, using the app, their
//! `settings.toml` as the setting's stories need it, and what their app
//! keeps (`usage.json`).

use crate::app::App;
use crate::person::at_app::{AppExpecting as _, TheirApp as _};
use crate::releases::UsageFactsTold;
use crate::usage_collector::{Request, UsageCollector};
use anyhow::{Context as _, Result, anyhow, bail};
use serde_json::{Value, json};
use std::time::Duration;
use yori_scenario::{CHECK_TIMEOUT, Expect, Person, poll};

/// How long a report that must not come is given to come: many times what
/// one takes from a click with every machine reached.
const NO_REPORT_WITHIN: Duration = Duration::from_secs(2);

/// How long reports nobody has said anything of take to be on: 10 s, until
/// the app has read again that `settings.toml` leaves them out.
const ON_BY_DEFAULT_WITHIN: Duration = CHECK_TIMEOUT.saturating_add(Duration::from_secs(10));

/// What their `settings.toml` says of usage reports.
#[derive(Debug, Clone, Copy)]
pub enum UsageSetting {
    /// `usage_reports = true`.
    On,
    /// `usage_reports = false`.
    Off,
    /// The file isn't there, as for a moment while it is replaced.
    Missing,
    /// A value that is neither on nor off.
    NotASwitch,
    /// The file is cut short, half saved: it isn't TOML.
    HalfSaved,
    /// The file is a link to one that isn't there.
    DanglingLink,
}

impl UsageSetting {
    /// Leave `app`'s `settings.toml` so.
    fn is_left_in(self, app: &App) -> Result<()> {
        match self {
            UsageSetting::On => app.writes_settings("usage_reports = true\n"),
            UsageSetting::Off => app.writes_settings("usage_reports = false\n"),
            UsageSetting::Missing => app.removes_settings(),
            UsageSetting::NotASwitch => app.writes_settings("usage_reports = \"no\"\n"),
            UsageSetting::HalfSaved => app.writes_settings("usage_reports = fal"),
            UsageSetting::DanglingLink => app.links_settings_to_nothing(),
        }
    }

    /// As `state` has the setting once the app has read it.
    fn read_as(self) -> Value {
        match self {
            UsageSetting::On => json!(true),
            UsageSetting::Off => json!(false),
            UsageSetting::Missing | UsageSetting::NotASwitch | UsageSetting::HalfSaved | UsageSetting::DanglingLink => {
                Value::Null
            }
        }
    }
}

/// An app person and the usage report.
pub trait UsageSteps {
    /// Their app, not open yet, reports to `collector`.
    fn reports_usage_to(&self, collector: &UsageCollector) -> Result<()>;

    /// Their app, not open yet, runs with no daemon of its own machine, as
    /// it always does on Windows.
    fn runs_without_a_daemon(&self) -> Result<()>;

    /// They use the app: a key pressed in its window.
    fn uses_the_app(&self) -> impl Future<Output = Result<()>> + Send;

    /// Their `settings.toml` is as `setting` says, as an editor or a sync
    /// tool leaves it; the step returns once the app, if it is open, has
    /// read it.
    fn leaves_the_usage_setting(&self, setting: UsageSetting) -> impl Future<Output = Result<()>> + Send;

    /// Their app can't save its settings, or `can` again.
    fn has_settings_that_save(&self, can: bool) -> impl Future<Output = Result<()>> + Send;

    /// Reports are on in their app, though nothing in `settings.toml` says so.
    fn sees_reports_on_by_default(&self) -> Expect<'_>;

    /// What their app, open now, is to say of itself in a report: by its own
    /// version, not the release it is given to compare its machines with.
    fn usage_facts_of_the_app(&self) -> impl Future<Output = Result<UsageFactsTold>> + Send;

    /// `collector` has got `n` reports in all: the last.
    fn sees_reports<'a>(&'a self, collector: &'a UsageCollector, n: usize) -> Expect<'a, Request>;

    /// They use the app and nothing more reaches `collector`.
    fn uses_the_app_unreported(&self, collector: &UsageCollector) -> impl Future<Output = Result<()>> + Send;

    /// Their app keeps no `usage.json`, nor anything written for one.
    fn sees_no_usage_kept(&self) -> Expect<'_>;

    /// Their app's `usage.json`, once it says a day was reported, or that
    /// none was.
    fn sees_usage_kept(&self, reported: bool) -> Expect<'_, Value>;
}

impl UsageSteps for Person {
    fn reports_usage_to(&self, collector: &UsageCollector) -> Result<()> {
        self.app()?.is_started_with("YORI_USAGE_COLLECTOR", collector.address())
    }

    fn runs_without_a_daemon(&self) -> Result<()> {
        self.app()?.is_started_with("YORI_REMOTE_ONLY", "1")
    }

    async fn uses_the_app(&self) -> Result<()> {
        let app = self.app()?;
        self.step("presses a key in Yori".to_string(), app.input(json!([{"type": "key", "key": "Escape"}]))).await
    }

    async fn leaves_the_usage_setting(&self, setting: UsageSetting) -> Result<()> {
        let app = self.app()?;
        self.step(format!("leaves the usage setting {setting:?} in settings.toml"), async {
            setting.is_left_in(app)?;
            if !app.is_open() {
                return Ok(());
            }
            app.until(CHECK_TIMEOUT, |s| (s["settings"]["values"]["usage_reports"] == setting.read_as()).then_some(()))
                .await
                .map_err(|seen| anyhow!("the app didn't read the setting\n{seen}"))
        })
        .await
    }

    async fn has_settings_that_save(&self, can: bool) -> Result<()> {
        let app = self.app()?;
        let what = if can { "can save settings again" } else { "can't save settings" };
        self.step(what.to_string(), async { app.settings_can_be_saved(can) }).await
    }

    fn sees_reports_on_by_default(&self) -> Expect<'_> {
        self.app_expect("sees usage reports on, left out of settings.toml".to_string(), |s| {
            (s["settings"]["values"]["usage_reports"] == true).then_some(())
        })
        .within(ON_BY_DEFAULT_WITHIN)
    }

    async fn usage_facts_of_the_app(&self) -> Result<UsageFactsTold> {
        let state = self.app()?.state().await?;
        let version = state["settings"]["machines"]["app"]["version"].as_str().context("the app says no version")?;
        Ok(UsageFactsTold::of_the_app(version))
    }

    fn sees_reports<'a>(&'a self, collector: &'a UsageCollector, n: usize) -> Expect<'a, Request> {
        Expect::new(
            self.steps().clone(),
            self.name(),
            format!("has sent {n} reports in all"),
            move |within| async move {
                let got = || async {
                    match collector.requests() {
                        requests if requests.len() == n => requests.last().cloned().ok_or(0),
                        requests => Err(requests.len()),
                    }
                };
                poll(within, got).await.map_err(|got| anyhow!("the collector got {got} reports, not {n}"))
            },
        )
    }

    async fn uses_the_app_unreported(&self, collector: &UsageCollector) -> Result<()> {
        let app = self.app()?;
        let before = collector.requests().len();
        self.step("uses Yori, and nothing is reported".to_string(), async {
            app.input(json!([{"type": "key", "key": "Escape"}])).await?;
            tokio::time::sleep(NO_REPORT_WITHIN).await;
            match collector.requests().get(before) {
                Some(request) => bail!("reported all the same: {}", request.report),
                None => Ok(()),
            }
        })
        .await
    }

    fn sees_no_usage_kept(&self) -> Expect<'_> {
        Expect::new(self.steps().clone(), self.name(), "keeps no usage ID".to_string(), move |within| async move {
            let app = self.app()?;
            let kept = || async {
                match app.usage_files() {
                    Ok(files) if files.is_empty() => Ok(()),
                    other => Err(format!("{other:?}")),
                }
            };
            poll(within, kept).await.map_err(|kept| anyhow!("still kept: {kept}"))
        })
    }

    fn sees_usage_kept(&self, reported: bool) -> Expect<'_, Value> {
        let what = format!("keeps a usage ID, today reported = {reported}");
        Expect::new(self.steps().clone(), self.name(), what, move |within| async move {
            let app = self.app()?;
            let kept = || async {
                match app.usage() {
                    Ok(usage) if usage["reported"].is_null() != reported => Ok(usage),
                    other => Err(format!("{other:?}")),
                }
            };
            poll(within, kept).await.map_err(|kept| anyhow!("it has {kept}")).context("usage.json")
        })
    }
}
