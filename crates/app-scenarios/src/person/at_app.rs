//! App people: someone using the real app at a machine,
//! `w.person("alice").on(&laptop).app()`, driven through its automation
//! socket (`crate::app`). Their steps are what a person does in the
//! window, each a `do` (a command by its id, as Jump anywhere runs it), an
//! `input` (keys, text) or a click on something by its rectangle in
//! `state`; their expectations wait on `state` (scenarios.md, "App
//! people", lists them).
//!
//! Opening and quitting the app, every machine in the sidebar with its
//! state, starring one, opening a session of any machine (or one shared
//! with them) from the sidebar, typing, taking control, splitting, any
//! command, any button; and what the later tasks of part 2 built
//! (the strip's groups, pins, files, git, agents), each step against the
//! `state` its task adds, named in the step's doc and in scenarios.md. A
//! step whose `state` isn't there fails at once, saying which task draws
//! it.

mod add_over_ssh;
mod agents;
mod app_state;
mod as_added;
mod bell;
mod builder;
mod chat;
mod clicking;
mod control;
mod end_questions;
mod expectations;
mod files;
mod git;
mod history;
mod machines;
pub(crate) mod native_fork;
mod notifications;
mod pane_menu;
mod person_card;
mod pins;
mod prediction;
mod private_panes;
mod share;
mod sidebar_files;
mod tabs;
mod terminal_steps;
mod typing;
mod worktrees;

pub use add_over_ssh::AddOverSshSteps;
pub use agents::AgentSteps;
pub(super) use app_state::pane_of;
pub use bell::BellSteps;
pub use builder::{AppPersonBuilder, SizedAppPersonBuilder};
pub use chat::AppChatSteps;
pub use control::AppControlSteps;
pub use end_questions::EndQuestionSteps;
pub use expectations::AppExpectations;
pub(crate) use expectations::AppExpecting;
pub use files::AppFileSteps;
pub use git::PaneBarGitSteps;
pub use history::HistorySteps;
pub use machines::{MachineState, MachineSteps, MachineWatch};
pub use notifications::NotificationSteps;
pub use pane_menu::PaneMenuSteps;
pub use person_card::PersonCardSteps;
pub use prediction::PredictionSteps;
pub use private_panes::PrivatePaneSteps;
pub use share::ShareSteps;
pub use sidebar_files::SidebarFileSteps;
pub use tabs::TabSteps;
pub use terminal_steps::AppTerminalSteps;
pub use typing::AppTypingSteps;
pub use worktrees::WorktreeSteps;

use crate::app::{App, TERMINALS};
use crate::person::at_app::terminal_steps::InTheAppsPanes as _;
use anyhow::{Result, anyhow, bail};
use app_state::terminals_open;
use clicking::settled;
use serde_json::{Value, json};
use std::sync::Arc;
use yori_automation::state;
use yori_scenario::{Person, Terminal};

/// An app person's steps in the app's window: opening and quitting it,
/// its settings, commands, keys, buttons and shots.
pub trait AppSteps {
    /// A picture of their app's window at `path` (a PNG), with the pointer
    /// moved away so no tooltip is in it: for a pull request's pictures of
    /// a screen the owner is asked about. Not a check.
    fn keeps_a_shot(&self, path: &std::path::Path) -> impl Future<Output = Result<()>> + Send;

    /// They open Yori: the app starts, and the step returns once its
    /// window answers and it has reached its machine's daemon.
    fn opens_app(&self) -> impl Future<Output = Result<()>> + Send;

    /// Their app's window gains (or loses) the keyboard focus, as the OS
    /// would say when they click on it (or on another app).
    fn focuses_window(&self, focused: bool) -> impl Future<Output = Result<()>> + Send;

    /// They set the string setting `key` to `value` in their
    /// `settings.toml`; the step returns once the app applies it.
    fn sets_setting(&self, key: &str, value: &str) -> impl Future<Output = Result<()>> + Send;

    /// They switch the on/off setting `key` in their `settings.toml`; the
    /// step returns once the app applies it.
    fn sets_switch(&self, key: &str, on: bool) -> impl Future<Output = Result<()>> + Send;

    /// "Keep terminal" (`terminal.keep`) in the pane that shows `t`: the
    /// step returns once the app hears its machine lists it `kept`.
    fn toggles_keep(&self, t: &Terminal, kept: bool) -> impl Future<Output = Result<()>> + Send;

    /// They quit Yori (as closing its window does); it must end cleanly.
    fn quits_app(&self) -> impl Future<Output = Result<()>> + Send;

    /// A PNG of their app's window, or of the pane showing `t`, at `path`
    /// (a screen with no board is shown to the owner as a
    /// shot, never committed).
    fn takes_a_shot(&self, path: &std::path::Path, t: Option<&Terminal>) -> impl Future<Output = Result<()>> + Send;

    /// Run a command by its id, as Jump anywhere runs it (`tab.new`,
    /// `pane.split-right`, `session.open` with the session's name).
    ///
    /// A command that opens a terminal is refused at 12 open, and a command a
    /// later task adds fails saying which (`PROVISIONAL_COMMANDS`).
    fn does(&self, command: &str, args: &[&str]) -> impl Future<Output = Result<()>> + Send;

    /// Press a key as `keys.toml` writes it (`cmd-t`, `Enter`, `ctrl-c`).
    /// A key that opens a terminal is refused at 12 open.
    fn presses(&self, key: &str) -> impl Future<Output = Result<()>> + Send;

    /// Click the button labelled `label` (anything clickable with a label:
    /// its tooltip), or the first whose label starts with it. A button that
    /// opens a terminal is refused at 12 open, and one a later task draws
    /// fails saying which (`PROVISIONAL_LABELS`). One wholly out of view
    /// (its hit area cut to nothing: below a scrolled page's fold) can't
    /// take a click, so it fails here, saying to scroll to it first
    /// ([`Person::scrolls_to`]), rather than a later step failing for
    /// a click that went nowhere.
    fn clicks(&self, label: &str) -> impl Future<Output = Result<()>> + Send;

    /// Scroll what holds the button labelled `label` (the wheel over it),
    /// once a frame lists it (a click may just have brought it), until it
    /// is wholly in view: a Machines card's foot below the window's edge,
    /// or a row of the Share dialog's People with access,
    /// whose hit area is cut to what shows.
    fn scrolls_to(&self, label: &str) -> impl Future<Output = Result<()>> + Send;

    /// Their app's process id, while it is open.
    fn app_pid(&self) -> Option<u32>;
}

impl AppSteps for Person {
    async fn keeps_a_shot(&self, path: &std::path::Path) -> Result<()> {
        let app = self.app()?;
        let s = app.state().await?;
        let (w, h) = (s["window"]["width"].as_f64().unwrap_or(960.0), s["window"]["height"].as_f64().unwrap_or(640.0));
        app.input(json!([{"type": "pointer", "action": "move", "x": w - 4.0, "y": h - 4.0}])).await?;
        app.ask(json!({"cmd": "shot", "path": path})).await.map(drop)
    }

    async fn opens_app(&self) -> Result<()> {
        let app = self.app()?;
        self.step(format!("opens Yori on {}", app.machine().name()), app.open()).await
    }

    async fn focuses_window(&self, focused: bool) -> Result<()> {
        let app = self.app()?;
        let what = if focused { "brings Yori to the front" } else { "turns to another app" };
        self.step(what.to_string(), async {
            app.input(json!([{"type": "focus", "focused": focused}])).await?;
            app.until(yori_scenario::CHECK_TIMEOUT, |s| (s["window"]["focused"] == focused).then_some(()))
                .await
                .map_err(|seen| anyhow!("the window's focus didn't change\n{seen}"))
        })
        .await
    }

    async fn sets_setting(&self, key: &str, value: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("sets {key} = {value:?} in settings.toml"), async {
            app.sets_setting(key, &format!("{value:?}"))?;
            app.until(yori_scenario::CHECK_TIMEOUT, |s| (s["settings"]["values"][key] == value).then_some(()))
                .await
                .map_err(|seen| anyhow!("the app didn't apply {key} = {value:?}\n{seen}"))
        })
        .await
    }

    async fn sets_switch(&self, key: &str, on: bool) -> Result<()> {
        let app = self.app()?;
        self.step(format!("sets {key} = {on} in settings.toml"), async {
            app.sets_setting(key, &on.to_string())?;
            app.until(yori_scenario::CHECK_TIMEOUT, |s| (s["settings"]["values"][key] == on).then_some(()))
                .await
                .map_err(|seen| anyhow!("the app didn't apply {key} = {on}\n{seen}"))
        })
        .await
    }

    async fn toggles_keep(&self, t: &Terminal, kept: bool) -> Result<()> {
        let app = self.app()?;
        let what = if kept { format!("keeps {t} from the app") } else { format!("no longer keeps {t}, from the app") };
        self.step(what, async {
            self.focuses(app, t).await?;
            app.run("terminal.keep", &[]).await?;
            app.until(yori_scenario::CHECK_TIMEOUT, |s| pane_of(s, t).is_some_and(|p| p["kept"] == kept).then_some(()))
                .await
                .map_err(|seen| anyhow!("the app doesn't show {t} as kept = {kept}\n{seen}"))
        })
        .await
    }

    async fn quits_app(&self) -> Result<()> {
        let app = self.app()?;
        self.step("quits Yori".to_string(), app.quit()).await
    }

    async fn takes_a_shot(&self, path: &std::path::Path, t: Option<&Terminal>) -> Result<()> {
        let app = self.app()?;
        let what = match t {
            Some(t) => format!("takes a shot of the pane of {t}"),
            None => "takes a shot of the window".to_string(),
        };
        self.step(what, async {
            let mut request = serde_json::json!({"cmd": "shot", "path": path});
            if let Some(t) = t {
                let s = app.state().await?;
                let Some(pane) = pane_of(&s, t) else { bail!("no pane shows {t}") };
                request["pane"] = pane["id"].clone();
            }
            let answer = app.ask(request).await?;
            anyhow::ensure!(answer["ok"] == true, "the app didn't take the shot: {answer}");
            Ok(())
        })
        .await
    }

    async fn does(&self, command: &str, args: &[&str]) -> Result<()> {
        let app = self.app()?;
        let what = match args {
            [] => format!("does `{command}`"),
            args => format!("does `{command} {}`", args.join(" ")),
        };
        self.step(what, async {
            if OPENS_COMMANDS.contains(&command) {
                self.under_the_cap(app).await?;
            }
            if let Err(e) = app.run(command, args).await {
                let task = PROVISIONAL_COMMANDS.iter().find(|(c, _)| *c == command).map(|(_, t)| *t);
                return match task {
                    Some(task) if format!("{e:#}").contains("no command called") => {
                        bail!("the app has no `{command}` yet: {task} adds it")
                    }
                    _ => Err(e),
                };
            }
            self.still_under_the_cap(app).await
        })
        .await
    }

    async fn presses(&self, key: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("presses {key}"), async {
            if OPENS_KEYS.contains(&key) {
                self.under_the_cap(app).await?;
            }
            app.input(json!([{"type": "key", "key": key}])).await?;
            self.still_under_the_cap(app).await
        })
        .await
    }

    async fn clicks(&self, label: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("clicks {label:?}"), async {
            let find = |s: &serde_json::Value| state::button(s, label).cloned();
            let s = app.state().await?;
            let Some(b) = find(&s) else {
                if let Some((_, task)) = PROVISIONAL_LABELS.iter().find(|(l, _)| label.starts_with(l)) {
                    bail!("the app has no {label:?} to click yet: {task} draws it");
                }
                bail!("there is no {label:?} to click; the buttons are: {:?}", state::labels(&s));
            };
            if OPENS_LABELS.iter().any(|l| b["label"].as_str().is_some_and(|b| b.starts_with(l))) {
                self.under_the_cap(app).await?;
            }
            let rect = settled(app, b["rect"].clone(), |s| find(s).map(|b| b["rect"].clone()))
                .await?
                .ok_or_else(|| anyhow!("{label:?} went before it could be clicked"))?;
            if rect["height"].as_f64().is_some_and(|h| h <= 0.0) || rect["width"].as_f64().is_some_and(|w| w <= 0.0) {
                bail!("{label:?} is out of view, so a click can't reach it ({rect}): scroll to it first");
            }
            app.click(&rect).await?;
            self.still_under_the_cap(app).await
        })
        .await
    }

    async fn scrolls_to(&self, label: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("scrolls {label:?} into view"), async {
            for _ in 0..20 {
                let listed = |s: &Value| state::button(s, label).map(|b| (b.clone(), s.clone()));
                let found = app.until(yori_scenario::CHECK_TIMEOUT, listed).await;
                let (b, s) = found.map_err(|seen| anyhow!("there is no {label:?} to scroll to\n{seen}"))?;
                let rect = &b["rect"];
                let (x, y, h) = (rect["x"].as_f64(), rect["y"].as_f64(), rect["height"].as_f64());
                let (Some(x), Some(y), Some(h)) = (x, y, h) else { bail!("{label:?} has no place: {rect}") };
                if h >= 20.0 {
                    return Ok(());
                }
                // The wheel over the page, under its headings: a button
                // below the window's edge has its hit area there, out of it.
                let page = state::button(&s, "Settings: Machines").map(|h| h["rect"].clone());
                let (px, py) = page
                    .and_then(|r| Some((r["x"].as_f64()? + 20.0, r["y"].as_f64()? + r["height"].as_f64()? + 80.0)))
                    .unwrap_or((x, y - 8.0));
                let rows = if y < py { -3 } else { 3 };
                app.input(json!([{"type": "scroll", "x": px, "y": py, "rows": rows}])).await?;
                // Look again once a frame has drawn the scroll (it moves
                // the button), never after a fixed time: a busy machine
                // may draw it later, and scrolling on before it has would
                // scroll past.
                let before = rect.clone();
                app.until(yori_scenario::CHECK_TIMEOUT, |s| match state::button(s, label) {
                    Some(b) => (b["rect"] != before).then_some(()),
                    None => Some(()),
                })
                .await
                .map_err(|seen| anyhow!("{label:?} didn't move when scrolled, short of being in view\n{seen}"))?;
            }
            bail!("{label:?} didn't come into view")
        })
        .await
    }

    fn app_pid(&self) -> Option<u32> {
        self.app().ok().and_then(|app| app.pid())
    }
}

/// An app person's app, and the cap on the terminals they open in it.
pub(crate) trait TheirApp {
    /// Their app, if they use it.
    fn app(&self) -> Result<&Arc<App>>;

    /// Refuse to open one more terminal at 12.
    async fn under_the_cap(&self, app: &App) -> Result<()>;

    /// Fail a step that left more than 12 terminals open, whatever opened them.
    async fn still_under_the_cap(&self, app: &App) -> Result<()>;
}

impl TheirApp for Person {
    fn app(&self) -> Result<&Arc<App>> {
        let added: Option<&dyn std::any::Any> = self.added_client().map(|added| added as &dyn std::any::Any);
        let app = added.and_then(|added| added.downcast_ref::<as_added::AppClient>()).map(|client| &client.0);
        app.ok_or_else(|| anyhow!("{self} doesn't use the app: make them with `.on(&m).app()`"))
    }

    async fn under_the_cap(&self, app: &App) -> Result<()> {
        let open = terminals_open(&app.state().await?);
        if open >= TERMINALS {
            bail!("{self} has {open} terminals open: an app person opens at most {TERMINALS}");
        }
        Ok(())
    }

    async fn still_under_the_cap(&self, app: &App) -> Result<()> {
        let open = terminals_open(&app.state().await?);
        if open > TERMINALS {
            bail!("{self} now has {open} terminals open: an app person opens at most {TERMINALS}");
        }
        Ok(())
    }
}

/// Commands that open a terminal (counted against the 12 an app person
/// may open).
const OPENS_COMMANDS: &[&str] = &["tab.new", "session.new", "pane.split-right", "pane.split-down", "agent.start"];
/// Keys that open a terminal by default (`keymaps/`).
const OPENS_KEYS: &[&str] = &["cmd-t", "cmd-n", "cmd-d", "cmd-shift-d"];
/// Buttons that open a terminal, by the start of their labels.
const OPENS_LABELS: &[&str] =
    &["New tab", "New session", "Split", "New terminal", "Start ", "Agent ", "Run in a terminal"];

/// Commands a later task of part 2 adds, with the task (scenarios.md, "App
/// people", the state the stories read; provisional until that task).
/// None now: the tasks that add the stories' commands are built.
const PROVISIONAL_COMMANDS: &[(&str, &str)] = &[];

/// Buttons a later task draws, by the start of their labels, with the task.
// (None now: the tasks that draw the stories' buttons are built.)
const PROVISIONAL_LABELS: &[(&str, &str)] = &[];
