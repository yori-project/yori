//! An app person's steps with a terminal: opening its session from the
//! sidebar, taking and handing back control, splitting, focusing its pane and
//! scrolling back.

use super::app_state::{pane_of, panes, session_row, sessions, terminal_name};
use super::clicking::settled;
use crate::app::App;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use yori_scenario::Person;
use yori_scenario::Terminal;

/// An app person's steps with a terminal: splitting and scrolling back.
pub trait AppTerminalSteps {
    /// Their app opens `t`'s session from the sidebar (as `attach`).
    fn opens_session(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;

    /// Split the pane that shows `t` to the right: a new pane, with a new
    /// terminal in `t`'s session, which this returns once it runs. At
    /// most 12 terminals open in one app.
    fn splits(&self, t: &Terminal) -> impl Future<Output = Result<Terminal>> + Send;

    /// As [`Person::splits`], the new pane below.
    fn splits_down(&self, t: &Terminal) -> impl Future<Output = Result<Terminal>> + Send;

    /// Scroll the pane that shows `t` back by `rows` (the wheel over it).
    fn scrolls_back(&self, t: &Terminal, rows: u32) -> impl Future<Output = Result<()>> + Send;
}

impl AppTerminalSteps for Person {
    async fn opens_session(&self, t: &Terminal) -> Result<()> {
        self.app_opens_session(t).await
    }

    async fn splits(&self, t: &Terminal) -> Result<Terminal> {
        self.splits_to(t, "pane.split-right", format!("splits the pane of {t}")).await
    }

    async fn splits_down(&self, t: &Terminal) -> Result<Terminal> {
        self.splits_to(t, "pane.split-down", format!("splits the pane of {t} down")).await
    }

    async fn scrolls_back(&self, t: &Terminal, rows: u32) -> Result<()> {
        let app = self.app()?;
        self.step(format!("scrolls {t} back {rows} rows"), async {
            let s = app.state().await?;
            let Some(p) = pane_of(&s, t) else { bail!("no pane of {self}'s shows {t}") };
            let (x, y) =
                yori_automation::centre(&p["terminal_rect"]).ok_or_else(|| anyhow!("{t}'s pane isn't drawn"))?;
            app.input(json!([{"type": "scroll", "x": x, "y": y, "rows": -i64::from(rows)}])).await
        })
        .await
    }
}

/// A terminal's pane in the app: opening its session, control, splitting and
/// focusing it, as every person does them (the app's
/// [`AddedClient`](yori_scenario::AddedClient)).
pub(crate) trait InTheAppsPanes {
    /// Open `t`'s session from the sidebar (a click on its row): the step
    /// returns once a pane shows `t`, attached.
    async fn app_opens_session(&self, t: &Terminal) -> Result<()>;

    /// Take control of `t` in its pane (`drive.take-or-hand-back`), unless they drive it.
    async fn app_takes(&self, t: &Terminal) -> Result<()>;

    /// Hand `t` back in its pane, if they drive it.
    async fn app_hands_back(&self, t: &Terminal) -> Result<()>;

    async fn splits_to(&self, t: &Terminal, command: &str, what: String) -> Result<Terminal>;

    /// Focus the pane that shows `t`, if it hasn't the focus: a click on
    /// its terminal, away from its buttons.
    async fn focuses(&self, app: &App, t: &Terminal) -> Result<()>;
}

impl InTheAppsPanes for Person {
    async fn app_opens_session(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("opens {} from the sidebar", t.session()), async {
            let row = listed_session(app, t).await?;
            let rect = settled(app, row["rect"].clone(), |s| session_row(s, t).map(|r| r["rect"].clone()))
                .await?
                .ok_or_else(|| anyhow!("{}'s row went before it could be clicked", t.session()))?;
            app.click(&rect).await?;
            app.until(yori_scenario::CHECK_TIMEOUT, |s| pane_of(s, t).filter(|p| p["state"] == "running").map(|_| ()))
                .await
                .map_err(|seen| anyhow!("no pane shows {t} after the click\n{seen}"))
        })
        .await
    }

    async fn app_takes(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("takes control of {t}"), async {
            self.focuses(app, t).await?;
            let s = app.state().await?;
            if pane_of(&s, t).is_some_and(|p| p["driving"] == true) {
                return Ok(());
            }
            app.run("drive.take-or-hand-back", &[]).await.map(|_| ())
        })
        .await
    }

    async fn app_hands_back(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("hands back {t}"), async {
            self.focuses(app, t).await?;
            let s = app.state().await?;
            if pane_of(&s, t).is_some_and(|p| p["driving"] != true) {
                bail!("{self} doesn't drive {t}");
            }
            app.run("drive.take-or-hand-back", &[]).await.map(|_| ())
        })
        .await
    }

    async fn splits_to(&self, t: &Terminal, command: &str, what: String) -> Result<Terminal> {
        let app = self.app()?;
        self.step(what, async {
            self.focuses(app, t).await?;
            self.under_the_cap(app).await?;
            let before = app.state().await?;
            let open: Vec<String> =
                panes(&before).iter().filter_map(|p| p["terminal"].as_str().map(str::to_string)).collect();
            app.run(command, &[]).await?;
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

    async fn focuses(&self, app: &App, t: &Terminal) -> Result<()> {
        let s = app.state().await?;
        let Some(p) = pane_of(&s, t) else { bail!("no pane of {self}'s shows {t}") };
        if p["focused"] == true {
            return Ok(());
        }
        if p["shown"] != true {
            bail!("the pane that shows {t} is in a tab that isn't shown");
        }
        let r = &p["terminal_rect"];
        let (x, y) = (r["x"].as_f64().unwrap_or(0.0) + 8.0, r["y"].as_f64().unwrap_or(0.0) + 8.0);
        app.input(json!([{"type": "pointer", "action": "click", "x": x, "y": y}])).await?;
        let id = p["id"].clone();
        app.until(yori_scenario::CHECK_TIMEOUT, |s| (s["focus"] == id).then_some(()))
            .await
            .map_err(|seen| anyhow!("the pane of {t} didn't take the focus\n{seen}"))
    }
}

/// The sidebar's row for `t`'s session, once it is there: a session started a
/// moment ago on another machine takes that long to be heard of.
pub(super) async fn listed_session(app: &App, t: &Terminal) -> Result<Value> {
    match app.until(yori_scenario::CHECK_TIMEOUT, |s| session_row(s, t).cloned()).await {
        Ok(row) => Ok(row),
        Err(seen) => {
            let listed = sessions(&app.state().await.map_err(|_| anyhow!("{seen}"))?);
            bail!("the sidebar doesn't list {}; it lists {listed}\n{seen}", t.session())
        }
    }
}
