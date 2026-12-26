//! The language an app person's app is in: the system it starts under, and
//! what every window of it says.

use crate::font_publisher::FontPublisher;
use crate::person::at_app::TheirApp as _;
use anyhow::{Context as _, Result, anyhow};
use serde_json::json;
use yori_automation::state;
use yori_scenario::{CHECK_TIMEOUT, EDITOR_OPENED, Person, poll};

/// An app person and the app's language.
pub trait LanguageSteps {
    /// Their app, not open yet, starts on a system in `locale`
    /// (`ja_JP.UTF-8`).
    fn has_a_system_in(&self, locale: &str) -> Result<()>;

    /// Their app, not open yet, starts on a system that has no font for
    /// Japanese, whose font on offer is `publisher`'s.
    fn has_no_japanese_font(&self, publisher: &FontPublisher) -> Result<()>;

    /// Their `settings.toml` holds two lines Yori doesn't know, which the
    /// footer goes on saying.
    fn leaves_two_mistakes_in_the_settings(&self) -> impl Future<Output = Result<()>> + Send;

    /// Their file for the language `tag` holds `text`, saved in place, as an
    /// editor does.
    fn saves_language_file(&self, tag: &str, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// The stand-in editor opened their file for the language `tag`, the
    /// first it opened, and nothing else; what the file holds.
    fn sees_language_file_open(&self, tag: &str) -> impl Future<Output = Result<String>> + Send;

    /// They type `text` into Jump anywhere, open.
    fn types_in_jump(&self, text: &str) -> impl Future<Output = Result<()>> + Send;

    /// Each of their app's windows, `windows` of them, has something labelled
    /// `label`.
    fn sees_in_every_window(&self, windows: usize, label: &str) -> impl Future<Output = Result<()>> + Send;
}

impl LanguageSteps for Person {
    fn has_a_system_in(&self, locale: &str) -> Result<()> {
        let app = self.app()?;
        app.is_started_with("LANG", locale)?;
        app.is_started_with("LC_ALL", locale)
    }

    fn has_no_japanese_font(&self, publisher: &FontPublisher) -> Result<()> {
        self.app()?.is_started_with("YORI_TEST_FONTS", publisher.address())
    }

    async fn leaves_two_mistakes_in_the_settings(&self) -> Result<()> {
        let app = self.app()?;
        self.step("leaves two mistakes in settings.toml".to_string(), async {
            app.writes_settings("no_such_setting = 1\nnor_this = 1\n")?;
            app.until(CHECK_TIMEOUT, |s| s["footer"].is_string().then_some(()))
                .await
                .map_err(|seen| anyhow!("the footer didn't say so\n{seen}"))
        })
        .await
    }

    async fn saves_language_file(&self, tag: &str, text: &str) -> Result<()> {
        let file = self.app()?.language_file(tag);
        self.step(format!("saves languages/{tag}.toml"), async {
            std::fs::write(&file, text).with_context(|| format!("writing {}", file.display()))
        })
        .await
    }

    async fn sees_language_file_open(&self, tag: &str) -> Result<String> {
        let app = self.app()?;
        let (file, noted) = (app.language_file(tag), app.machine().home().join(EDITOR_OPENED));
        self.step(format!("sees languages/{tag}.toml open in the editor"), async {
            let only = format!("[{}]\n", file.display());
            poll(CHECK_TIMEOUT, || async {
                let opened = std::fs::read_to_string(&noted).unwrap_or_default();
                if opened == only { Ok(()) } else { Err(format!("it opened {opened:?}")) }
            })
            .await
            .map_err(|seen| anyhow!("{seen}"))?;
            std::fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))
        })
        .await
    }

    async fn types_in_jump(&self, text: &str) -> Result<()> {
        let app = self.app()?;
        let typed = app.input(json!([{"type": "text", "text": text}]));
        self.step(format!("types {text:?} in Jump anywhere"), typed).await
    }

    async fn sees_in_every_window(&self, windows: usize, label: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("sees {label:?} in each of {windows} windows"), async {
            poll(CHECK_TIMEOUT, || async {
                let s = app.state().await.map_err(|e| e.to_string())?;
                let ids: Vec<_> = s["windows"].as_array().into_iter().flatten().map(|w| w["id"].clone()).collect();
                if ids.len() != windows {
                    return Err(format!("{} windows", ids.len()));
                }
                for id in ids {
                    let asked = json!({"cmd": "state", "window": id});
                    let s = app.ask(asked).await.map_err(|e| e.to_string())?;
                    if state::button(&s, label).is_none() {
                        return Err(format!("window {id} has {:?}", state::labels(&s)));
                    }
                }
                Ok(())
            })
            .await
            .map_err(|seen| anyhow!("{seen}"))
        })
        .await
    }
}
