//! The app's update pill: what `state`'s
//! `update_pill` says of it (its words as the model has them and as the
//! footer drew them, what a click would update, the rail's dot, how many
//! machines weren't updated), clicking it and the words beside it, and
//! `reopens`, the count a harness build keeps in place of reopening.

use crate::person::at_app::AppExpectations as _;
use crate::person::at_app::AppExpecting as _;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use yori_scenario::Expect;
use yori_scenario::Machine;
use yori_scenario::Person;

/// An app person and the update pill.
pub trait UpdatePillSteps {
    /// The app knows the version this machine and each of `others` runs
    /// (the Machines cards), and shows no update pill.
    fn sees_no_update_pill(&self, others: &[&Machine]) -> Expect<'_>;

    /// The pill offers an update, drawn in the sidebar's footer with
    /// `words`: to `version` (none: only machines are behind), a click
    /// updating this machine and then exactly `servers`, as its tooltip
    /// says.
    fn sees_the_update_pill_offer(&self, words: &str, version: Option<&str>, servers: &[&Machine]) -> Expect<'_>;

    /// The pill is in `state` (`updating`, `reopen`, `failed`) and says
    /// `words`, in the sidebar's footer.
    fn sees_the_update_pill_say(&self, state: &str, words: &str) -> Expect<'_>;

    /// The pill says it is updating some machine of `of`, and a click on
    /// it would do nothing.
    fn sees_the_update_pill_updating(&self, of: usize) -> Expect<'_>;

    /// Beside the pill, `count` machines are said not to be updated.
    fn sees_machines_not_updated_beside_the_pill(&self, count: usize) -> Expect<'_>;

    /// The sidebar is its rail, and the gear there has the update dot (no
    /// pill is drawn).
    fn sees_the_update_dot_on_the_rail(&self) -> Expect<'_>;

    /// They click the update pill, where the footer drew it.
    fn clicks_the_update_pill(&self) -> impl Future<Output = Result<()>> + Send;

    /// They click the words beside the pill ("1 not updated").
    fn clicks_not_updated_beside_the_pill(&self) -> impl Future<Output = Result<()>> + Send;

    /// Settings → App is shown, and says of the last "Update all" that
    /// `count` machines weren't updated, naming `machine` with why.
    fn sees_settings_say_why_it_was_not_updated(&self, count: usize, machine: &Machine) -> Expect<'_>;

    /// "Reopen Yori" was asked for `count` times since the app opened (a
    /// harness build counts them and starts nothing).
    fn sees_reopens_counted(&self, count: u64) -> Expect<'_>;
}

impl UpdatePillSteps for Person {
    fn sees_no_update_pill(&self, others: &[&Machine]) -> Expect<'_> {
        let others: Vec<String> = others.iter().map(|m| m.name().to_string()).collect();
        self.sees_that("knows every machine's version and sees no update pill", move |s| {
            let machines = &s["settings"]["machines"];
            let known = |name: &str| {
                machines["cards"]
                    .as_array()
                    .is_some_and(|cards| cards.iter().any(|c| c["name"] == name && c["version"]["runs"].is_string()))
            };
            machines["this"]["version"]["runs"].is_string()
                && others.iter().all(|name| known(name))
                && s["update_pill"]["shown"] == false
                && s["update_pill"]["rect"].is_null()
        })
    }

    fn sees_the_update_pill_offer(&self, words: &str, version: Option<&str>, servers: &[&Machine]) -> Expect<'_> {
        let app_machine = self.app().map(|app| app.machine().name().to_string()).unwrap_or_default();
        let names: Vec<String> = servers.iter().map(|m| m.name().to_string()).collect();
        let updates: Vec<String> = std::iter::once(app_machine).chain(names.iter().cloned()).collect();
        let tooltip = format!(
            "Updates this machine to {}{}",
            version.unwrap_or("the latest release"),
            if names.is_empty() { String::new() } else { format!(", then {}", names.join(" and ")) }
        );
        let (words, version) = (words.to_string(), version.map(str::to_string));
        self.app_expect(format!("sees the pill {words:?}, which says {tooltip:?}"), move |s| {
            let pill = &s["update_pill"];
            (pill["state"] == "offer"
                && pill["words"] == words.as_str()
                && pill["drawn"] == words.as_str()
                && pill["version"] == json!(version)
                && pill["updates"] == json!(updates)
                && pill["tooltip"] == tooltip.as_str()
                && pill["rect"].is_object())
            .then_some(())
        })
    }

    fn sees_the_update_pill_say(&self, state: &str, words: &str) -> Expect<'_> {
        let (state, words) = (state.to_string(), words.to_string());
        self.app_expect(format!("sees the pill say {words:?}"), move |s| {
            let pill = &s["update_pill"];
            (pill["state"] == state.as_str() && pill["words"] == words.as_str() && pill["drawn"] == words.as_str())
                .then_some(())
        })
    }

    fn sees_the_update_pill_updating(&self, of: usize) -> Expect<'_> {
        self.app_expect(format!("sees the pill say it is updating, of {of} machines"), move |s| {
            let pill = &s["update_pill"];
            let at = pill["at"].as_u64()?;
            (pill["state"] == "updating"
                && pill["of"] == of
                && pill["clickable"] == false
                && pill["drawn"] == format!("Updating {at} of {of}…").as_str())
            .then_some(())
        })
    }

    fn sees_machines_not_updated_beside_the_pill(&self, count: usize) -> Expect<'_> {
        let beside = format!("{count} not updated");
        self.app_expect(format!("sees {beside:?} beside the pill"), move |s| {
            let pill = &s["update_pill"];
            (pill["not_updated"] == count && pill["beside"] == beside.as_str() && pill["beside_rect"].is_object())
                .then_some(())
        })
    }

    fn sees_the_update_dot_on_the_rail(&self) -> Expect<'_> {
        self.sees_that("sees the update dot on the rail's gear", |s| {
            let pill = &s["update_pill"];
            s["sidebar"]["rail"] == true && pill["shown"] == true && pill["dot"].is_object() && pill["rect"].is_null()
        })
    }

    async fn clicks_the_update_pill(&self) -> Result<()> {
        self.clicks_drawn("clicks the update pill", "rect").await
    }

    async fn clicks_not_updated_beside_the_pill(&self) -> Result<()> {
        self.clicks_drawn("clicks the words beside the update pill", "beside_rect").await
    }

    fn sees_settings_say_why_it_was_not_updated(&self, count: usize, machine: &Machine) -> Expect<'_> {
        let (name, counted) = (machine.name().to_string(), format!("{count} not updated: "));
        self.app_expect(format!("sees Settings → App say why {name} wasn't updated"), move |s| {
            let said = s["settings"]["machines"]["app"]["said"]["text"].as_str()?;
            let (_, whys) = said.split_once(&counted)?;
            (s["settings"]["section"] == "general" && s["settings"]["tab"].is_string() && whys.contains(&name))
                .then_some(())
        })
    }

    fn sees_reopens_counted(&self, count: u64) -> Expect<'_> {
        self.sees_that(&format!("sees {count} reopen asked for"), move |s| s["reopens"] == count)
    }
}

/// Clicking what the update pill drew.
pub(crate) trait UpdatePillClicks {
    /// Click the middle of what `state`'s `update_pill` says was drawn at `key`.
    async fn clicks_drawn(&self, what: &str, key: &'static str) -> Result<()>;
}

impl UpdatePillClicks for Person {
    async fn clicks_drawn(&self, what: &str, key: &'static str) -> Result<()> {
        let app = self.app()?;
        self.step(what.to_string(), async {
            let drawn = |s: &Value| Some(s["update_pill"][key].clone()).filter(Value::is_object);
            let rect = app
                .until(yori_scenario::CHECK_TIMEOUT, drawn)
                .await
                .map_err(|seen| anyhow!("the footer drew nothing there to click\n{seen}"))?;
            app.click(&rect).await
        })
        .await
    }
}
