//! Typing in the app: keys into a terminal, text committed at once as an input
//! method does, into a card or a settings field, and `yori` run in a pane.

use super::app_state::pane_of;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::terminal_steps::InTheAppsPanes as _;
use anyhow::{Result, anyhow, bail};
use serde_json::json;
use yori_automation::state;
use yori_scenario::Terminal;
use yori_scenario::{Person, typing};

/// An app person typing: text committed at once, into a card or a field, and
/// `yori` run in a pane.
pub trait AppTypingSteps {
    /// Double click the first visible word in a terminal.
    fn selects_first_word(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;
    /// Send an IME preedit to the window's current input target.
    fn composes(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// Deliver a commit without changing the focused control.
    fn commits_text(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// Type `text` into the card that has the keyboard (the SSH address
    /// card's field), as an input method commits it: once
    /// the card is open.
    fn types_in_the_card(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// Type `text`, a key at a time, into the settings tab's field that
    /// has the keyboard (a Machines card's name or SSH address): once one does.
    fn types_in_the_field(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// Type `text` into `t` as one input, as an input method commits it
    /// (not a key at a time): one message to the program however long.
    fn types_at_once(&self, t: &Terminal, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// They run `yori <args>` in the pane that shows `t` (a terminal on the
    /// app's own machine, whose `YORI_HOME` it inherits), typed as a person
    /// types it, and wait until its window says `done`.
    fn runs_yori_in(&self, t: &Terminal, args: &[&str], done: &str) -> impl Future<Output = Result<()>> + Send;
}

impl AppTypingSteps for Person {
    async fn selects_first_word(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("double clicks the first word of {t}"), async {
            let s = app.state().await?;
            let p = pane_of(&s, t).ok_or_else(|| anyhow!("missing terminal"))?;
            let r = &p["terminal_rect"];
            let x = r["x"].as_f64().ok_or_else(|| anyhow!("missing left"))? + 5.0;
            let y = r["y"].as_f64().ok_or_else(|| anyhow!("missing top"))? + 8.0;
            let click = json!({"type":"pointer","action":"click","x":x,"y":y});
            app.input(json!([click, click])).await?;
            // A covered window need not get a redraw. Sharing requires the selection
            // to match the rendered terminal, so draw the pane in the scratch home.
            app.ask(json!({"cmd": "shot", "pane": p["id"]})).await?;
            Ok(())
        })
        .await
    }
    async fn composes(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step("updates the input method composition".into(), app.input(json!([{"type":"ime", "preedit":text}])))
            .await
    }

    async fn commits_text(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step("commits composed text".into(), app.input(json!([{"type":"ime", "commit":text}]))).await
    }

    async fn types_in_the_card(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("types {text:?} in the SSH address card"), async {
            app.until(yori_scenario::CHECK_TIMEOUT, |s| (!s["ssh_card"].is_null()).then_some(()))
                .await
                .map_err(|seen| anyhow!("no SSH address card is open\n{seen}"))?;
            app.input(json!([{"type": "ime", "commit": text}])).await
        })
        .await
    }

    async fn types_in_the_field(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("types {text:?} in the field"), async {
            app.until(yori_scenario::CHECK_TIMEOUT, |s| (!s["settings"]["machines"]["typing"].is_null()).then_some(()))
                .await
                .map_err(|seen| anyhow!("no field of the settings tab has the keyboard\n{seen}"))?;
            app.input(json!([{"type": "text", "text": text}])).await
        })
        .await
    }

    async fn types_at_once(&self, t: &Terminal, text: &str) -> Result<()> {
        let app = self.app()?;
        let what = format!("types {} characters at once into {t}", text.chars().count());
        self.steps()
            .record(self.name(), what, async {
                if let Some(why) = untypable(text) {
                    bail!("{self} {why}");
                }
                self.focuses(app, t).await?;
                app.input(json!([{"type": "ime", "commit": text}])).await
            })
            .await
    }

    async fn runs_yori_in(&self, t: &Terminal, args: &[&str], done: &str) -> Result<()> {
        let app = self.app()?;
        let what = format!("runs `yori {}` in {t}", args.join(" "));
        self.step(what, async {
            let bin = yori_scenario::yori_binary().await?;
            let line = format!("{} {}\r", bin.display(), args.join(" "));
            self.focuses(app, t).await?;
            app.input(json!([{"type": "text", "text": line}])).await?;
            let done = done.to_string();
            app.until(yori_scenario::CHECK_TIMEOUT, |s| {
                // Read as one line: a long command wraps at the pane's edge.
                let rows = state::screen_rows(pane_of(s, t)?);
                (rows.iter().any(|r| r.contains(&done)) || rows.concat().contains(&done)).then_some(())
            })
            .await
            .map_err(|seen| anyhow!("{t} never said {done:?}\n{seen}"))
        })
        .await
    }
}

/// Typing into a terminal's pane, as every person types (the app's
/// [`AddedClient`](yori_scenario::AddedClient)).
pub(crate) trait AppTyping {
    /// Type into the pane that shows `t`, focusing it first (a click on it).
    async fn app_types(&self, t: &Terminal, text: &str) -> Result<()>;
}

impl AppTyping for Person {
    async fn app_types(&self, t: &Terminal, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(typing(text), async {
            if let Some(why) = untypable(text) {
                bail!("{self} {why}");
            }
            self.focuses(app, t).await?;
            app.input(json!([{"type": "text", "text": text}])).await
        })
        .await
    }
}

/// Why `text` can't be typed at the app, if it can't: a control character
/// other than Enter and Tab, which no key types, so the app would send
/// nothing for it and the step would pass while the program read nothing
/// (S-051's `\x03`). Its chord is
/// pressed instead ([`Person::presses`]).
fn untypable(text: &str) -> Option<String> {
    let c = text.chars().find(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))?;
    let key = match c {
        '\u{1}'..='\u{1a}' => format!("ctrl-{}", char::from(b'a' + c as u8 - 1)),
        '\u{1b}' => "Escape".into(),
        '\u{7f}' => "Backspace".into(),
        _ => "its key".into(),
    };
    Some(format!(
        "can't type {c:?} at the app: no key types it, so the app would send nothing; press it instead \
         (`presses(\"{key}\")`)"
    ))
}

#[cfg(test)]
mod tests;
