//! Links in the app: holding the link key (⌘ on macOS, Ctrl
//! elsewhere), pointing at and clicking text a program marked as a link,
//! and what `state` says of links: `hover_link` (the link marked under
//! the pointer and its cells), `links` (what was opened and copied) and
//! `window.cursor` (the pointer's shape).

use super::at_app::pane_of;
use crate::person::at_app::AppExpecting as _;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

/// The link key as an automation event names it.
const LINK_KEY: &str = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };

/// An app person and links a program marked.
pub trait LinkSteps {
    /// They hold the link key and nothing else (`held`), or let go of
    /// every modifier, as the OS says it to the app.
    fn holds_the_link_key(&self, held: bool) -> impl Future<Output = Result<()>> + Send;

    /// They point at the first character of `text` on the pane that shows
    /// `t` (the first row it is on), with what they hold held.
    fn points_at(&self, t: &Terminal, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// The width of `t`'s terminal, as the pane that shows it says.
    fn columns_of(&self, t: &Terminal) -> impl Future<Output = Result<u16>> + Send;

    /// They click on the first character of `text` on the pane that shows
    /// `t`, with what they hold held.
    fn clicks_on(&self, t: &Terminal, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// They right-click on the first character of `text` on the pane that
    /// shows `t`, with what they hold held.
    fn right_clicks_on(&self, t: &Terminal, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// The link to `target` is marked under the pointer, over exactly the
    /// cells `spans` (row, first column, one past the last), and the
    /// pointer is a hand.
    fn sees_link_marked(&self, target: &str, spans: &[(u16, u16, u16)]) -> Expect<'_>;

    /// No link is marked.
    fn sees_no_link_marked(&self) -> Expect<'_>;

    /// The app has asked to open `opened` links since it opened, the last
    /// one to `last`.
    fn sees_links_opened(&self, opened: u64, last: Option<&str>) -> Expect<'_>;

    /// "Copy link" put the link to `target` on the clipboard.
    fn sees_link_copied(&self, target: &str) -> Expect<'_>;
}

impl LinkSteps for Person {
    async fn holds_the_link_key(&self, held: bool) -> Result<()> {
        let app = self.app()?;
        let what = if held { format!("holds {LINK_KEY}") } else { format!("lets go of {LINK_KEY}") };
        let keys: &[&str] = if held { &[LINK_KEY] } else { &[] };
        self.step(what, app.input(json!([{"type": "modifiers", "held": keys}]))).await
    }

    async fn points_at(&self, t: &Terminal, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("points at {text:?} on {t}"), async {
            let (x, y) = point_of(&app.state().await?, t, text)?;
            app.input(json!([{"type": "pointer", "action": "move", "x": x, "y": y}])).await
        })
        .await
    }

    async fn columns_of(&self, t: &Terminal) -> Result<u16> {
        let app = self.app()?;
        self.step(format!("looks at how wide {t} is"), async {
            let s = app.state().await?;
            let p = pane_of(&s, t).ok_or_else(|| anyhow!("no pane shows {t}"))?;
            let cols = p["size"]["cols"].as_u64().ok_or_else(|| anyhow!("the pane of {t} has no size"))?;
            Ok(u16::try_from(cols)?)
        })
        .await
    }

    async fn clicks_on(&self, t: &Terminal, text: &str) -> Result<()> {
        self.clicks_with("left", format!("clicks {text:?} on {t}"), t, text).await
    }

    async fn right_clicks_on(&self, t: &Terminal, text: &str) -> Result<()> {
        self.clicks_with("right", format!("right-clicks {text:?} on {t}"), t, text).await
    }

    fn sees_link_marked(&self, target: &str, spans: &[(u16, u16, u16)]) -> Expect<'_> {
        let target = target.to_string();
        let spans: Vec<Value> =
            spans.iter().map(|(row, from, to)| json!({"row": row, "from": from, "to": to})).collect();
        self.app_expect(format!("sees the link to {target} marked over {}", json!(spans)), move |s| {
            let link = &s["hover_link"];
            (link["target"] == target.as_str() && link["spans"] == json!(spans) && s["window"]["cursor"] == "pointer")
                .then_some(())
        })
    }

    fn sees_no_link_marked(&self) -> Expect<'_> {
        self.app_expect("sees no link marked".into(), |s| s["hover_link"].is_null().then_some(()))
    }

    fn sees_links_opened(&self, opened: u64, last: Option<&str>) -> Expect<'_> {
        let last = last.map(str::to_string);
        self.app_expect(format!("sees {opened} links opened, the last {last:?}"), move |s| {
            (s["links"]["opened"] == opened && s["links"]["last"] == json!(last)).then_some(())
        })
    }

    fn sees_link_copied(&self, target: &str) -> Expect<'_> {
        let target = target.to_string();
        self.app_expect(format!("sees the link to {target} copied"), move |s| {
            (s["links"]["copied"] == target.as_str()).then_some(())
        })
    }
}

/// Clicking a marked link with a button held.
pub(crate) trait ClicksLinks {
    async fn clicks_with(&self, button: &str, what: String, t: &Terminal, text: &str) -> Result<()>;
}

impl ClicksLinks for Person {
    async fn clicks_with(&self, button: &str, what: String, t: &Terminal, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(what, async {
            let (x, y) = point_of(&app.state().await?, t, text)?;
            app.input(json!([{"type": "pointer", "action": "click", "button": button, "x": x, "y": y}])).await
        })
        .await
    }
}

/// The middle of the cell where `text` first starts on the screen of the
/// pane that shows `t`, in the window: found on the screen as it is now
/// (`rows`), as the app finds links, not on the last frame drawn, and
/// placed through the pane's crop.
fn point_of(s: &Value, t: &Terminal, text: &str) -> Result<(f64, f64)> {
    let p = pane_of(s, t).ok_or_else(|| anyhow!("no pane shows {t}"))?;
    let rows = p["rows"].as_array().ok_or_else(|| anyhow!("the pane of {t} has no screen"))?;
    let (row, col) = find(rows, text).ok_or_else(|| anyhow!("{text:?} isn't on the screen of {t}"))?;
    let (rect, crop) = (&p["terminal_rect"], &p["drawn"]["crop"]);
    let at = |v: &Value, k: &str| v[k].as_f64().ok_or_else(|| anyhow!("the pane of {t} has no place: {v}"));
    let (x, y, w, h) = (at(rect, "x")?, at(rect, "y")?, at(&s["cell"], "width")?, at(&s["cell"], "height")?);
    let (left, top) = (at(crop, "col")?, at(crop, "row")?);
    Ok((x + (col as f64 - left + 0.5) * w, y + (row as f64 - top + 0.5) * h))
}

/// The row and column where `text` first starts in `rows`.
fn find(rows: &[Value], text: &str) -> Option<(usize, usize)> {
    rows.iter().enumerate().find_map(|(r, line)| {
        let line = line.as_str()?;
        line.find(text).map(|c| (r, line[..c].chars().count()))
    })
}
