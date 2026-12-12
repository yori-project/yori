//! The person card an avatar opens: clicking an avatar on a pane's bar,
//! what the card says (`person_card`), and its buttons.

use super::app_state::pane_of;
use super::clicking::settled;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::expectations::AppExpecting as _;
use anyhow::{Result, anyhow};
use serde_json::Value;
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

/// An app person and the person card: opened from an avatar, read, and
/// closed.
pub trait PersonCardSteps {
    /// `name`'s avatar is drawn on the bar of the pane that shows `t`
    /// (a bar too narrow for its title drops the avatars).
    fn sees_the_avatar_drawn(&self, t: &Terminal, name: &str) -> Expect<'_>;

    /// Click `name`'s avatar on the bar of the pane that shows `t`
    /// (`panes[].bar.members[].rect`): their card opens there.
    fn clicks_the_avatar_of(&self, t: &Terminal, name: &str) -> impl Future<Output = Result<()>> + Send;

    /// The window's person card is open, of `name`, its line starting
    /// with `line`, with the member controls or without them: it returns
    /// the card's state (`person_card.card`).
    fn sees_the_person_card(&self, name: &str, line: &str, controls: bool) -> Expect<'_, Value>;

    /// No person card or list is open (`person_card` is null).
    fn sees_no_person_card(&self) -> Expect<'_>;

    /// Someone else drives the pane that shows `t`, and its bar offers
    /// them `link` ("ask", "take"), or nothing (`None`): this app only
    /// watches there, as its session's listing makes it a Viewer.
    fn sees_the_bar_offer(&self, t: &Terminal, link: Option<&str>) -> Expect<'_>;
}

impl PersonCardSteps for Person {
    fn sees_the_avatar_drawn(&self, t: &Terminal, name: &str) -> Expect<'_> {
        let (t, name) = (t.clone(), name.to_string());
        self.app_expect(format!("sees {name}'s avatar drawn on the bar of {t}"), move |s| {
            avatar_rect(s, &t, &name).map(drop)
        })
    }

    async fn clicks_the_avatar_of(&self, t: &Terminal, name: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("clicks {name}'s avatar on the bar of {t}"), async {
            let find = |s: &Value| avatar_rect(s, t, name);
            let s = app.state().await?;
            let rect = find(&s).ok_or_else(|| anyhow!("{name} has no avatar drawn on the bar of {t}"))?;
            let rect =
                settled(app, rect, find).await?.ok_or_else(|| anyhow!("{name}'s avatar went before the click"))?;
            app.click(&rect).await
        })
        .await
    }

    fn sees_the_person_card(&self, name: &str, line: &str, controls: bool) -> Expect<'_, Value> {
        let (name, line) = (name.to_string(), line.to_string());
        let with = if controls { "with" } else { "without" };
        self.app_expect(format!("sees {name}'s card say {line:?}, {with} the role choice"), move |s| {
            let card = &s["person_card"]["card"];
            let said = card["line"].as_str().is_some_and(|l| l.starts_with(&line));
            (card["name"] == name.as_str() && said && card["controls"].is_object() == controls).then(|| card.clone())
        })
    }

    fn sees_no_person_card(&self) -> Expect<'_> {
        self.app_expect("sees no person card".to_string(), |s| s["person_card"].is_null().then_some(()))
    }

    fn sees_the_bar_offer(&self, t: &Terminal, link: Option<&str>) -> Expect<'_> {
        let (t, link) = (t.clone(), link.map(str::to_string));
        let offer = link.clone().unwrap_or_else(|| "nothing: watch only".into());
        self.app_expect(format!("sees the bar of {t} offer {offer}"), move |s| {
            let p = pane_of(s, &t)?;
            let bar = &p["bar"];
            let offered = bar["link"].as_str().map(str::to_string);
            (p["driving"] == false && bar["driver"].is_string() && offered == link).then_some(())
        })
    }
}

/// Where `name`'s avatar is drawn on the bar of the pane that shows `t`.
fn avatar_rect(s: &Value, t: &Terminal, name: &str) -> Option<Value> {
    let members = pane_of(s, t)?["bar"]["members"].as_array()?;
    let person = members.iter().find(|m| m["name"] == name)?;
    person["rect"].is_object().then(|| person["rect"].clone())
}
