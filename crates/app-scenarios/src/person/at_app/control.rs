//! Control in the pane: the bar's links, the card that asks the driver, what
//! is announced, and keys that go nowhere while someone else drives.

use super::app_state::pane_of;
use super::clicking::settled;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::expectations::AppExpecting as _;
use anyhow::{Result, anyhow, bail};
use serde_json::Value;
use yori_automation::state;
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

// Driving between people (D26): the pane bar's
// words and link, the driver's card, and the pane's brief notes.
/// An app person and control in the pane: the bar's links, the card that asks
/// the driver, and what is announced.
pub trait AppControlSteps {
    /// Click the button labelled `label` (or the first whose label starts
    /// with it) inside the pane that shows `t`: its bar's link ("Ask to
    /// drive", "Take control", "Cancel request", "Hand back"), or its
    /// card's "Hand over" or "Not now".
    fn clicks_on_the_pane(&self, t: &Terminal, label: &str) -> impl Future<Output = Result<()>> + Send;

    /// The pane that shows `t` has the driver's card, `asker` asking first: it
    /// returns the card's state.
    fn sees_the_card(&self, t: &Terminal, asker: &str) -> Expect<'_, Value>;

    /// The pane that shows `t` has no card: nobody asks them, the driver.
    fn sees_no_card(&self, t: &Terminal) -> Expect<'_>;

    /// The pane that shows `t` says `text` in its brief note: a change of
    /// control, or how an ask ended. Shown for 3 s.
    fn sees_announced(&self, t: &Terminal, text: &str) -> Expect<'_>;

    /// Keys typed into the pane that shows `t` went nowhere, and it says
    /// so in the needs-you colour, its note and its bar both (D26): "kai
    /// drives: your keys go nowhere · ⌘J ask".
    fn sees_keys_go_nowhere(&self, t: &Terminal) -> Expect<'_>;

    /// The bar of the pane that shows `t` says `words` of who drives, exactly:
    /// "kai drives · ask", "asked kai · cancel", "nobody drives · type to
    /// drive".
    fn sees_the_bar_say(&self, t: &Terminal, words: &str) -> Expect<'_>;

    /// The pane that shows `t` was refused, in the daemon's words: `text`
    /// is in what it says went wrong last.
    fn sees_refused_on(&self, t: &Terminal, text: &str) -> Expect<'_>;

    /// The pane that shows `t` asks to drive it.
    fn asks_in_the_pane(&self, t: &Terminal) -> Expect<'_>;

    /// `text` is nowhere on the screen of the pane that shows `t`. Checks
    /// at once: put it after a positive check.
    fn never_sees_on_the_pane(&self, t: &Terminal, text: &str) -> impl Future<Output = Result<()>> + Send;
}

impl AppControlSteps for Person {
    async fn clicks_on_the_pane(&self, t: &Terminal, label: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("clicks {label:?} on the pane of {t}"), async {
            let find = |s: &Value| -> Option<Value> {
                let pane = pane_of(s, t)?;
                let inside = |b: &&Value| {
                    let (r, p) = (&b["rect"], &pane["rect"]);
                    let (Some(x), Some(y), Some(px), Some(py), Some(pw), Some(ph)) = (
                        r["x"].as_f64(),
                        r["y"].as_f64(),
                        p["x"].as_f64(),
                        p["y"].as_f64(),
                        p["width"].as_f64(),
                        p["height"].as_f64(),
                    ) else {
                        return false;
                    };
                    x >= px && y >= py && x <= px + pw && y <= py + ph
                };
                let labelled = |b: &&Value| b["label"].as_str().is_some_and(|l| l == label || l.starts_with(label));
                s["buttons"].as_array()?.iter().filter(inside).find(labelled).cloned()
            };
            let s = app.state().await?;
            if find(&s).is_none() {
                bail!("the pane of {t} has no {label:?} to click; the buttons are: {:?}", state::labels(&s));
            }
            let rect = settled(app, find(&s).map(|b| b["rect"].clone()).unwrap_or_default(), |s| {
                find(s).map(|b| b["rect"].clone())
            })
            .await?
            .ok_or_else(|| anyhow!("{label:?} went before it could be clicked"))?;
            app.click(&rect).await
        })
        .await
    }

    fn sees_the_card(&self, t: &Terminal, asker: &str) -> Expect<'_, Value> {
        let (t, asker) = (t.clone(), asker.to_string());
        self.app_expect(format!("sees {asker} ask to drive {t} on its card"), move |s| {
            pane_of(s, &t).map(|p| p["card"].clone()).filter(|c| c["asker"] == asker.as_str())
        })
    }

    fn sees_no_card(&self, t: &Terminal) -> Expect<'_> {
        let t = t.clone();
        self.app_expect(format!("sees no card on {t}"), move |s| {
            pane_of(s, &t).filter(|p| p["card"].is_null()).map(|_| ())
        })
    }

    fn sees_announced(&self, t: &Terminal, text: &str) -> Expect<'_> {
        let (t, text) = (t.clone(), text.to_string());
        self.app_expect(format!("sees {text:?} announced on {t}"), move |s| {
            pane_of(s, &t).filter(|p| p["announced"]["text"].as_str().is_some_and(|a| a.contains(&text))).map(|_| ())
        })
    }

    fn sees_keys_go_nowhere(&self, t: &Terminal) -> Expect<'_> {
        let t = t.clone();
        self.app_expect(format!("sees their keys go nowhere in {t}"), move |s| {
            pane_of(s, &t)
                .filter(|p| {
                    p["announced"]["needs_you"] == true
                        && p["bar"]["needs_you"] == true
                        && p["bar"]["driver"].as_str().is_some_and(|d| d.contains("your keys go nowhere"))
                })
                .map(|_| ())
        })
    }

    fn sees_the_bar_say(&self, t: &Terminal, words: &str) -> Expect<'_> {
        let (t, words) = (t.clone(), words.to_string());
        self.app_expect(format!("sees {words:?} on the bar of {t}"), move |s| {
            pane_of(s, &t).filter(|p| p["bar"]["driver"] == words.as_str()).map(|_| ())
        })
    }

    fn sees_refused_on(&self, t: &Terminal, text: &str) -> Expect<'_> {
        let (t, text) = (t.clone(), text.to_string());
        self.app_expect(format!("is refused {text:?} on {t}"), move |s| {
            pane_of(s, &t).filter(|p| p["error"].as_str().is_some_and(|e| e.contains(&text))).map(|_| ())
        })
    }

    fn asks_in_the_pane(&self, t: &Terminal) -> Expect<'_> {
        let t = t.clone();
        self.app_expect(format!("asks to drive {t}"), move |s| {
            pane_of(s, &t).filter(|p| p["asking"] == true).map(|_| ())
        })
    }

    async fn never_sees_on_the_pane(&self, t: &Terminal, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("never saw {text:?} in {t}"), async {
            let s = app.state().await?;
            let Some(p) = pane_of(&s, t) else { bail!("no pane shows {t}") };
            if state::screen_rows(p).iter().any(|r| r.contains(text)) {
                bail!("{text:?} is on the screen of {t}: {:?}", state::screen_rows(p));
            }
            Ok(())
        })
        .await
    }
}
