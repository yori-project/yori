//! Snippets in the app: the file an editor leaves, the form in Settings,
//! and running one from Jump anywhere, read from `state`'s `snippets`
//! (`items`, `status`, `saving`, `selected` and `form`) and `jump`.

use super::at_app::pane_of;
use crate::person::at_app::AppExpecting as _;
use crate::person::at_app::AppSteps as _;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use yori_automation::state::screen_rows;
use yori_scenario::{CHECK_TIMEOUT, Expect, Person, Terminal};

/// An app person and their snippets.
pub trait SnippetSteps {
    /// Their `snippets.toml` holds `text`, as an editor or a sync tool
    /// leaves it.
    fn leaves_in_the_snippets_file(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// What their `snippets.toml` holds.
    fn snippets_file(&self) -> Result<String>;

    /// Only they may read `snippets.toml`.
    fn alone_can_read_the_snippets_file(&self) -> Result<()>;

    /// The app has exactly the snippets `(name, command)`, in order.
    fn sees_snippets(&self, snippets: &[(&str, &str)]) -> Expect<'_>;

    /// They triple-click the first row of `t`'s pane, which selects it.
    fn selects_the_first_line_of(&self, t: &Terminal) -> impl Future<Output = Result<()>> + Send;

    /// They type `text`, a key at a time, into the form's field that has
    /// the keyboard: once the form is open.
    fn types_in_the_snippet_form(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// The form is open with `name` and `command` in it.
    fn sees_the_snippet_form(&self, name: &str, command: &str) -> Expect<'_>;

    /// The form is open and says it didn't save, for `reason`.
    fn sees_the_snippet_form_refuse(&self, reason: &str) -> Expect<'_>;

    /// No form is open.
    fn sees_no_snippet_form(&self) -> Expect<'_>;

    /// They press ⌘K, type `name`, and wait until the snippet of that name
    /// is listed.
    fn finds_the_snippet(&self, name: &str) -> impl Future<Output = Result<()>> + Send;

    /// [`SnippetSteps::finds_the_snippet`], then the arrows down to it.
    fn selects_the_snippet(&self, name: &str) -> impl Future<Output = Result<()>> + Send;

    /// [`SnippetSteps::selects_the_snippet`], then Enter.
    fn picks_the_snippet(&self, name: &str) -> impl Future<Output = Result<()>> + Send;

    /// Jump anywhere is still open, saying `reason`; they close it.
    fn is_refused_the_snippet(&self, reason: &str) -> impl Future<Output = Result<()>> + Send;

    /// `line` is on exactly one row of `t`'s screen, whole.
    fn sees_once(&self, t: &Terminal, line: &str) -> Expect<'_>;
}

impl SnippetSteps for Person {
    async fn leaves_in_the_snippets_file(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step("leaves snippets.toml changed".into(), async { app.writes_snippets(text) }).await
    }

    fn snippets_file(&self) -> Result<String> {
        self.app()?.snippets()
    }

    fn alone_can_read_the_snippets_file(&self) -> Result<()> {
        let mode = self.app()?.snippets_mode()?;
        anyhow::ensure!(mode == 0o600, "snippets.toml has mode {mode:o}");
        Ok(())
    }

    fn sees_snippets(&self, snippets: &[(&str, &str)]) -> Expect<'_> {
        let wanted: Vec<Value> = snippets.iter().map(|(n, c)| json!({"name": n, "command": c})).collect();
        self.app_expect(format!("sees the snippets {snippets:?}"), move |s| {
            let listed = s["snippets"]["items"].as_array()?;
            let listed: Vec<Value> =
                listed.iter().map(|i| json!({"name": i["name"], "command": i["command"]})).collect();
            (listed == wanted).then_some(())
        })
    }

    async fn selects_the_first_line_of(&self, t: &Terminal) -> Result<()> {
        let app = self.app()?;
        self.step(format!("triple-clicks the first line of {t}"), async {
            let s = app.state().await?;
            let rect = pane_of(&s, t).ok_or_else(|| anyhow!("no pane shows {t}"))?["terminal_rect"].clone();
            let at = |side: &str| rect[side].as_f64().ok_or_else(|| anyhow!("{t} has no place: {rect}"));
            let click = json!({"type": "pointer", "action": "triple-click", "x": at("x")? + 5.0, "y": at("y")? + 8.0});
            app.input(json!([click])).await?;
            app.until(CHECK_TIMEOUT, |s| pane_of(s, t)?["selection"].as_str().filter(|s| !s.is_empty()).map(|_| ()))
                .await
                .map_err(|seen| anyhow!("nothing was selected\n{seen}"))
        })
        .await
    }

    async fn types_in_the_snippet_form(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("types {text:?} in the snippet form"), async {
            app.until(CHECK_TIMEOUT, |s| s["snippets"]["form"].is_object().then_some(()))
                .await
                .map_err(|seen| anyhow!("no snippet form is open\n{seen}"))?;
            app.input(json!([{"type": "text", "text": text}])).await
        })
        .await
    }

    fn sees_the_snippet_form(&self, name: &str, command: &str) -> Expect<'_> {
        let (name, command) = (name.to_string(), command.to_string());
        self.app_expect(format!("sees the snippet form with {name:?} and {command:?}"), move |s| {
            let form = &s["snippets"]["form"];
            (form["name"] == name.as_str() && form["command"] == command.as_str()).then_some(())
        })
    }

    fn sees_the_snippet_form_refuse(&self, reason: &str) -> Expect<'_> {
        let reason = reason.to_string();
        self.app_expect(format!("sees the snippet form say {reason:?}"), move |s| {
            s["snippets"]["form"]["error"].as_str()?.contains(&reason).then_some(())
        })
    }

    fn sees_no_snippet_form(&self) -> Expect<'_> {
        self.app_expect("sees no snippet form".to_string(), |s| {
            (s["snippets"].is_object() && s["snippets"]["form"].is_null()).then_some(())
        })
    }

    async fn finds_the_snippet(&self, name: &str) -> Result<()> {
        self.presses("cmd-k").await?;
        let app = self.app()?;
        self.step(format!("types {name:?} in Jump anywhere"), async {
            app.input(json!([{"type": "text", "text": name}])).await?;
            app.until(CHECK_TIMEOUT, |s| snippet_at(s, name).map(|_| ()))
                .await
                .map_err(|seen| anyhow!("Jump anywhere doesn't list the snippet {name:?}\n{seen}"))
        })
        .await
    }

    async fn selects_the_snippet(&self, name: &str) -> Result<()> {
        self.finds_the_snippet(name).await?;
        let app = self.app()?;
        let s = app.state().await?;
        let at = snippet_at(&s, name).ok_or_else(|| anyhow!("the snippet {name:?} went from the list"))?;
        for _ in 0..at {
            self.presses("down").await?;
        }
        Ok(())
    }

    async fn picks_the_snippet(&self, name: &str) -> Result<()> {
        self.selects_the_snippet(name).await?;
        self.presses("enter").await
    }

    async fn is_refused_the_snippet(&self, reason: &str) -> Result<()> {
        let wanted = reason.to_string();
        self.app_expect(format!("is refused in Jump anywhere: {reason:?}"), move |s| {
            s["jump"]["message"].as_str()?.contains(&wanted).then_some(())
        })
        .await?;
        self.presses("escape").await
    }

    fn sees_once(&self, t: &Terminal, line: &str) -> Expect<'_> {
        let (t, line) = (t.clone(), line.to_string());
        self.app_expect(format!("sees {line:?} once in {t}"), move |s| {
            (screen_rows(pane_of(s, &t)?).iter().filter(|r| r.trim_end() == line).count() == 1).then_some(())
        })
    }
}

/// Where Jump anywhere lists the snippet called `name`.
fn snippet_at(s: &Value, name: &str) -> Option<usize> {
    s["jump"]["items"].as_array()?.iter().position(|i| i["kind"] == "snippet" && i["title"] == name)
}
