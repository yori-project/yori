//! Find in a terminal in the app: opening the find
//! field on a pane, typing in it, and what `state` says of a pane's find
//! (`panes[].find`: `query`, `case`, `regex`, `count`, `current`, `said`,
//! `error`, and `lit[]`, each match lit in the view with its `row`,
//! `from` and `to`, one past its last column, and whether it is the
//! `current` one).

use super::at_app::pane_of;
use crate::person::at_app::AppExpecting as _;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

/// An app person and find in a terminal.
pub trait FindSteps {
    /// They press ⌘F (Ctrl+Shift+F off the Mac), the pane that shows `t`
    /// focused already: the step returns once its find field is open.
    fn opens_find(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;

    /// They type `text` into the find field that has the keyboard, a key
    /// at a time.
    fn types_in_find(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// The find field on `t`'s pane looks for `query`, with `count`
    /// matches and `current` (from 0) the one gone to.
    fn sees_found(&self, t: &Terminal, query: &str, count: u64, current: Option<u64>) -> Expect<'_>;

    /// The find field on `t`'s pane says what's wrong with its pattern,
    /// `error`, in place of a count, and finds nothing.
    fn sees_find_error(&self, t: &Terminal, error: &str) -> Expect<'_>;

    /// The matches lit on the row of `t`'s view that reads `row` are
    /// exactly `spans` (first column, one past the last), and the current
    /// match is the one starting at `current`, if it is on that row.
    fn sees_lit(&self, t: &Terminal, row: &str, spans: &[(u16, u16)], current: Option<u16>) -> Expect<'_>;

    /// `t`'s pane has no find field and nothing lit.
    fn sees_find_closed(&self, t: &Terminal) -> Expect<'_>;
}

impl FindSteps for Person {
    async fn opens_find(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("opens find on {t}"), async {
            app.input(json!([{"type": "key", "key": "cmd-f"}])).await?;
            app.until(yori_scenario::CHECK_TIMEOUT, |s| pane_of(s, t).filter(|p| p["find"].is_object()).map(|_| ()))
                .await
                .map_err(|seen| anyhow!("no find field opened on {t}\n{seen}"))
        })
        .await
    }

    async fn types_in_find(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("types {text:?} in find"), app.input(json!([{"type": "text", "text": text}]))).await
    }

    fn sees_found(&self, t: &Terminal, query: &str, count: u64, current: Option<u64>) -> Expect<'_> {
        let (t, query) = (t.clone(), query.to_string());
        let what = format!("sees {count} found for {query:?} on {t}, the current one {current:?}");
        self.app_expect(what, move |s| {
            let find = &pane_of(s, &t)?["find"];
            (find["query"] == query.as_str()
                && find["count"] == count
                && find["current"] == json!(current)
                && find["error"].is_null())
            .then_some(())
        })
    }

    fn sees_find_error(&self, t: &Terminal, error: &str) -> Expect<'_> {
        let (t, error) = (t.clone(), error.to_string());
        self.app_expect(format!("sees find on {t} say {error:?}"), move |s| {
            let find = &pane_of(s, &t)?["find"];
            (find["error"] == error.as_str() && find["said"] == error.as_str() && find["count"] == 0).then_some(())
        })
    }

    fn sees_lit(&self, t: &Terminal, row: &str, spans: &[(u16, u16)], current: Option<u16>) -> Expect<'_> {
        let (t, row, spans) = (t.clone(), row.to_string(), spans.to_vec());
        let what = format!("sees {spans:?} lit on {row:?} in {t}, the current one at {current:?}");
        self.app_expect(what, move |s| {
            let p = pane_of(s, &t)?;
            let at = view_row(p, &row)?;
            let lit: Vec<&Value> =
                p["find"]["lit"].as_array()?.iter().filter(|l| l["row"].as_u64() == Some(at)).collect();
            let found: Vec<(u16, u16)> =
                lit.iter().filter_map(|l| Some((column(&l["from"])?, column(&l["to"])?))).collect();
            let lit_current = lit.iter().find(|l| l["current"] == true).and_then(|l| column(&l["from"]));
            (found == spans && lit_current == current).then_some(())
        })
    }

    fn sees_find_closed(&self, t: &Terminal) -> Expect<'_> {
        let t = t.clone();
        self.app_expect(format!("sees find closed on {t}"), move |s| pane_of(s, &t)?["find"].is_null().then_some(()))
    }
}

/// The row of the pane's view (as its frame counts them, the crop's rows
/// above it included) that reads `text`.
fn view_row(pane: &Value, text: &str) -> Option<u64> {
    let drawn = pane["drawn"]["rows"].as_array()?;
    let at = drawn.iter().position(|r| r.as_str().is_some_and(|r| r.trim_end() == text))?;
    Some(at as u64 + pane["drawn"]["crop"]["row"].as_u64()?)
}

fn column(v: &Value) -> Option<u16> {
    v.as_u64().and_then(|c| u16::try_from(c).ok())
}
