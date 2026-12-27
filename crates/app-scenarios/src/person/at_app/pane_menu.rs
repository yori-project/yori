//! The pane menu a right click opens, its rows, splitting from it, and the
//! selection echoed with its mark.

use super::app_state::{pane_of, panes, terminal_name};
use super::clicking::{click_labelled, settled};
use crate::app::App;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::expectations::AppExpecting as _;
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

// Reading aloud and the pane menu (S-102): `echo`
// (`available`, `speaking`, `text`, `pane`, `spoken`), `tabs[].echo`
// and `pane_menu` (`pane`, `items` with `label`, `key`, `dimmed`).
/// An app person and the pane menu a right click opens, and the selection
/// echoed.
pub trait PaneMenuSteps {
    /// A right click in the middle of the pane that shows `t`, with Shift
    /// held or not.
    fn right_clicks_the_pane_of(&self, t: &Terminal, shift: bool) -> impl Future<Output = Result<()>> + Send;

    /// The pane menu is open on the pane that shows `t`, its rows exactly
    /// `rows`: each one's label and whether it is dimmed (`pane_menu`).
    fn sees_pane_menu(&self, t: &Terminal, rows: &[(&str, bool)]) -> Expect<'_>;

    /// No pane menu is open (`pane_menu` is null).
    fn sees_no_pane_menu(&self) -> Expect<'_>;

    /// Click the pane menu's row labelled `label`: the topmost thing so
    /// labelled, which the open menu's row is.
    fn picks_from_the_pane_menu(&self, label: &str) -> impl Future<Output = Result<()>> + Send;

    /// As [`Person::splits`], by the pane menu's row `label` ("Split
    /// right", "Split down") on the pane that shows `t`, whose menu is
    /// open: the new pane's terminal, once it runs.
    fn splits_from_the_pane_menu(&self, t: &Terminal, label: &str) -> impl Future<Output = Result<Terminal>> + Send;

    /// The voice reads text that has `text` in it (`None`: it is silent),
    /// and the app has asked for `spoken` reads since it opened
    /// (`echo.speaking`, `echo.text`, `echo.echoes`).
    fn sees_echo(&self, text: Option<&str>, spoken: u64) -> Expect<'_>;

    /// The tab holding `t`'s pane has the echo mark, or hasn't
    /// (`tabs[].echo`).
    fn sees_echo_mark(&self, t: &Terminal, marked: bool) -> Expect<'_>;

    /// Click the echo mark in the strip ("Stop echo"): there is
    /// one, on the tab being read from, and no pane menu is open.
    fn clicks_the_echo_mark(&self) -> impl Future<Output = Result<()>> + Send;

    /// The voice finishes what it was reading, as the OS would say
    /// (the `echo` input event: a harness build's voice never finishes
    /// by itself).
    fn the_voice_finishes(&self) -> impl Future<Output = Result<()>> + Send;

    /// The machine prepares to sleep or locks its screen (harness `mic` input
    /// event so scenarios verify instant microphone auto-off).
    fn system_sleeps_or_locks(&self) -> impl Future<Output = Result<()>> + Send;
}

impl PaneMenuSteps for Person {
    async fn right_clicks_the_pane_of(&self, t: &Terminal, shift: bool) -> Result<()> {
        let app = self.app()?;
        let what = if shift { "Shift-right-clicks" } else { "right-clicks" };
        self.step(format!("{what} the pane of {t}"), async {
            let s = app.state().await?;
            let Some(p) = pane_of(&s, t) else { bail!("no pane of {self}'s shows {t}") };
            if p["shown"] != true {
                bail!("the pane that shows {t} is in a tab that isn't shown");
            }
            let (x, y) = yori_automation::centre(&p["terminal_rect"])
                .ok_or_else(|| anyhow!("the pane of {t} has no place: {}", p["terminal_rect"]))?;
            let mods: &[&str] = if shift { &["shift"] } else { &[] };
            app.input(json!([{"type": "pointer", "action": "click", "button": "right", "x": x, "y": y, "mods": mods}]))
                .await
        })
        .await
    }

    fn sees_pane_menu(&self, t: &Terminal, rows: &[(&str, bool)]) -> Expect<'_> {
        let t2 = t.clone();
        let rows: Vec<(String, bool)> = rows.iter().map(|(l, d)| (l.to_string(), *d)).collect();
        let listed: Vec<String> =
            rows.iter().map(|(l, d)| if *d { format!("{l} (dimmed)") } else { l.clone() }).collect();
        let what = format!("sees the pane menu on {t}: {}", listed.join(", "));
        self.drawn_expect(what, "pane_menu", move |s| {
            let menu = &s["pane_menu"];
            let on = menu["pane"] == pane_of(s, &t2)?["id"];
            let items = menu["items"].as_array()?;
            let same = items.len() == rows.len()
                && items.iter().zip(&rows).all(|(i, (l, d))| i["label"] == l.as_str() && i["dimmed"] == *d);
            (on && same).then_some(())
        })
    }

    fn sees_no_pane_menu(&self) -> Expect<'_> {
        self.drawn_expect("sees no pane menu".into(), "pane_menu", |s| s["pane_menu"].is_null().then_some(()))
    }

    async fn picks_from_the_pane_menu(&self, label: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("picks {label:?} from the pane menu"), async { click_menu_row(app, label).await }).await
    }

    async fn splits_from_the_pane_menu(&self, t: &Terminal, label: &str) -> Result<Terminal> {
        let app = self.app()?;
        self.step(format!("picks {label:?} from the pane menu of {t}"), async {
            self.under_the_cap(app).await?;
            let before = app.state().await?;
            let open: Vec<String> =
                panes(&before).iter().filter_map(|p| p["terminal"].as_str().map(str::to_string)).collect();
            click_menu_row(app, label).await?;
            let new = app
                .until(yori_scenario::CHECK_TIMEOUT, |s| {
                    panes(s).iter().find_map(|p| {
                        let id = p["terminal"].as_str()?;
                        (p["state"] == "running" && !open.iter().any(|o| o == id)).then(|| id.to_string())
                    })
                })
                .await
                .map_err(|seen| anyhow!("no new pane ran a terminal\n{seen}"))?;
            let s = app.state().await?;
            let name = terminal_name(&s, &new).ok_or_else(|| anyhow!("the sidebar doesn't list {new}"))?;
            Ok(t.named_in_session(&name))
        })
        .await
    }

    fn sees_echo(&self, text: Option<&str>, spoken: u64) -> Expect<'_> {
        let text = text.map(str::to_string);
        let what = match &text {
            Some(t) => format!("hears {t:?} read aloud, read {spoken}"),
            None => format!("hears nothing read aloud, after {spoken} reads"),
        };
        self.drawn_expect(what, "echo", move |s| {
            let speech = &s["echo"];
            let said = match &text {
                Some(t) => {
                    speech["speaking"] == true && speech["text"].as_str().is_some_and(|x| x.contains(t.as_str()))
                }
                None => speech["speaking"] == false && speech["text"].is_null(),
            };
            (said && speech["echoes"] == spoken).then_some(())
        })
    }

    fn sees_echo_mark(&self, t: &Terminal, marked: bool) -> Expect<'_> {
        let what = if marked { "sees the echo mark on the tab of" } else { "sees no echo mark on the tab of" };
        let t2 = t.clone();
        self.drawn_expect(format!("{what} {t}"), "echo", move |s| {
            let tab = pane_of(s, &t2)?["tab"].clone();
            let tab = s["tabs"].as_array()?.iter().find(|x| x["id"] == tab)?;
            (tab["echo"] == marked).then_some(())
        })
    }

    async fn clicks_the_echo_mark(&self) -> Result<()> {
        let app = self.app()?;
        self.step("clicks the echo mark".into(), async {
            if !app.state().await?["pane_menu"].is_null() {
                bail!("the pane menu is open: its \"Stop echo\" isn't the tab's echo mark");
            }
            click_labelled(app, "Stop echo").await
        })
        .await
    }

    async fn the_voice_finishes(&self) -> Result<()> {
        let app = self.app()?;
        self.step("hears the voice finish".into(), async {
            app.input(json!([{"type": "echo", "action": "finish"}])).await
        })
        .await
    }

    async fn system_sleeps_or_locks(&self) -> Result<()> {
        let app = self.app()?;
        self.step("system sleeps or locks screen".into(), async {
            app.input(json!([{"type": "mic", "action": "sleep"}])).await
        })
        .await
    }
}

/// Click the topmost thing labelled exactly `label`: a row of the pane
/// menu, which is drawn over everything.
async fn click_menu_row(app: &App, label: &str) -> Result<()> {
    let find = |s: &Value| {
        if s["pane_menu"].is_null() {
            return None;
        }
        s["buttons"].as_array()?.iter().rev().find(|b| b["label"] == label).map(|b| b["rect"].clone())
    };
    let s = app.state().await?;
    let Some(rect) = find(&s) else {
        bail!("the pane menu has no {label:?} to pick: {}", s["pane_menu"]);
    };
    let rect = settled(app, rect, find).await?.ok_or_else(|| anyhow!("{label:?} went before it could be picked"))?;
    app.click(&rect).await
}
