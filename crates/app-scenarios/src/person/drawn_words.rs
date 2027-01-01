//! The words an app person's window draws, each with where it came from
//! (`state`'s `texts`, which only a harness build answers).

use crate::app::App;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yori_automation::texts::parts;
use yori_scenario::{CHECK_TIMEOUT, Person, poll};

/// What Japanese never starts a line with.
const CLOSING_MARKS: &[char] = &['。', '、', '」', '』', '）', '！', '？', '・', 'ー', 'っ', 'ッ', 'ゃ', 'ャ'];

/// What every view may draw as it is in any language: Yori's name, its
/// mark's letter and its version, and the shell.
const AS_WRITTEN: &[&str] = &["Yori", "yori", "y", concat!("v", env!("CARGO_PKG_VERSION")), "sh"];

/// Something of the app's that opens, as [`DrawnWordSteps`] checks it.
#[derive(Debug, Clone, Copy)]
pub struct View {
    /// What the story calls it.
    pub called: &'static str,
    /// A message only it draws, once all it waits for has come.
    pub draws: &'static str,
    /// What it draws as it is in any language: commands, settings and their
    /// values.
    pub as_written: &'static [&'static str],
}

/// An app person and where their window's words came from.
pub trait DrawnWordSteps {
    /// The settled frame shows the whole line.
    fn sees_drawn_line(&self, line: &str) -> impl Future<Output = Result<()>> + Send;

    /// They see `view`. Every word of the window is a language pack's, one of
    /// `names`, or the same in every language (a key, a path, an address, a
    /// number), and each text of Yori's own cut short has the rest in its
    /// tooltip.
    ///
    /// `names` come from the story, not from `state`, which says some words
    /// as they are drawn and so would vouch for one no pack has.
    fn sees_only_pack_words(&self, view: &View, names: &[&str]) -> impl Future<Output = Result<()>> + Send;

    /// Something their window says goes over more than one line, and no line
    /// starts with a mark that closes one.
    fn sees_no_line_start_with_a_closing_mark(&self) -> impl Future<Output = Result<()>> + Send;
}

impl DrawnWordSteps for Person {
    async fn sees_drawn_line(&self, line: &str) -> Result<()> {
        let app = self.app()?;
        self.step(format!("sees {line:?}"), async {
            poll(CHECK_TIMEOUT, || async {
                let state = drawn(app).await?;
                let lines: Vec<_> = texts(&state).iter().filter_map(|text| text["text"].as_str()).collect();
                if lines.contains(&line) { Ok(()) } else { Err(format!("the window draws {lines:?}")) }
            })
            .await
            .map_err(|seen| anyhow!("{seen}"))
        })
        .await
    }

    async fn sees_only_pack_words(&self, view: &View, names: &[&str]) -> Result<()> {
        let app = self.app()?;
        let known: Vec<&str> = [AS_WRITTEN, view.as_written, names].concat();
        let looks = poll(CHECK_TIMEOUT, || async {
            let s = drawn(app).await?;
            let texts = texts(&s);
            let messages: Vec<&str> =
                texts.iter().flat_map(parts).filter_map(|part| part["message"].as_str()).collect();
            if !messages.contains(&view.draws) {
                return Err(format!("no {:?} is drawn, but {messages:?}", view.draws));
            }
            let commands = commands(&s);
            let wrong: Vec<String> = texts.iter().filter_map(|text| wrong_with(text, &known, &commands)).collect();
            if wrong.is_empty() { Ok(()) } else { Err(wrong.join("\n")) }
        });
        self.step(format!("sees only words of the language's in {}", view.called), async {
            looks.await.map_err(|seen| anyhow!("{seen}"))
        })
        .await
    }

    async fn sees_no_line_start_with_a_closing_mark(&self) -> Result<()> {
        let app = self.app()?;
        let looks = poll(CHECK_TIMEOUT, || async {
            let s = drawn(app).await?;
            if !texts(&s).iter().any(|text| lines_of(text, texts(&s)) > 1) {
                return Err("nothing drawn goes over more than one line".into());
            }
            let starts_badly =
                |text: &&Value| text["text"].as_str().is_some_and(|words| words.starts_with(CLOSING_MARKS));
            let badly: Vec<&Value> = texts(&s).iter().filter(starts_badly).collect();
            if badly.is_empty() { Ok(()) } else { Err(format!("{badly:?}")) }
        });
        self.step("sees no line start with a closing mark".to_string(), async {
            looks.await.map_err(|seen| anyhow!("{seen}"))
        })
        .await
    }
}

/// `state` with the window's words, every frame it was asked for drawn.
async fn drawn(app: &App) -> Result<Value, String> {
    let s = app.ask(json!({"cmd": "state", "texts": true})).await.map_err(|e| e.to_string())?;
    if s["perf"]["frame_wanted"] == false { Ok(s) } else { Err("the window has more to draw".into()) }
}

fn texts(s: &Value) -> &[Value] {
    s["texts"].as_array().map(Vec::as_slice).unwrap_or_default()
}

/// How many lines the message `text` is one of has: those right under one
/// another from the same left edge.
fn lines_of(text: &Value, texts: &[Value]) -> usize {
    let same = |other: &&Value| {
        text["message"].is_string() && other["message"] == text["message"] && other["rect"]["x"] == text["rect"]["x"]
    };
    let tops: BTreeMap<String, ()> = texts.iter().filter(same).map(|t| (t["rect"]["y"].to_string(), ())).collect();
    tops.len()
}

/// The programs of the sessions listed, by the commands that started them.
fn commands(s: &Value) -> Vec<&str> {
    let sessions = ["sessions", "shared"].iter().flat_map(|list| s["sidebar"][*list].as_array().into_iter().flatten());
    let terminals = sessions.flat_map(|session| session["terminals"].as_array().into_iter().flatten());
    terminals.filter_map(|terminal| terminal["command"].as_str()).collect()
}

/// What is wrong with `text`: words from nowhere, or Yori's own cut with
/// nothing that says the rest.
fn wrong_with(text: &Value, known: &[&str], commands: &[&str]) -> Option<String> {
    let unknown = |part: &&Value| {
        let words = part["text"].as_str().unwrap_or_default();
        part["from"] == "as_sent"
            || part["from"] == "theirs" && !is_known(words, known) && !is_of_a_command(words, commands)
    };
    if let Some(part) = parts(text).into_iter().find(unknown) {
        return Some(format!("{} is no language's and no name, in {}", part["text"], text["text"]));
    }
    (text["from"] == "message" && text["cut"] == true && text["tooltip"] != true)
        .then(|| format!("{} is cut, and nothing says the rest", text["text"]))
}

/// Whether `words` are one of `known`, or the same in every language by their
/// form.
fn is_known(words: &str, known: &[&str]) -> bool {
    // A terminal is its session's name and a number.
    let name = words.rsplit_once('/').filter(|(_, number)| number.parse::<u32>().is_ok()).map_or(words, |(of, _)| of);
    let named = known.iter().any(|one| *one == name || one.to_uppercase() == words);
    named || !words.contains(char::is_alphabetic) || is_initials(words) || is_key(words) || is_measured(words)
}

fn is_initials(words: &str) -> bool {
    words.len() <= 2 && words.chars().all(|c| c.is_ascii_uppercase())
}

/// Whether `words` are a key and those held with it, as each system writes
/// them (`Ctrl+Shift+K`, `⇧⌘K`).
fn is_key(words: &str) -> bool {
    let bare = words.trim_start_matches(['⌃', '⌥', '⇧', '⌘']);
    let key = ["Ctrl+", "Shift+", "Alt+"].iter().fold(bare, |rest, held| rest.strip_prefix(held).unwrap_or(rest));
    key.len() < words.len() && key.chars().count() == 1
}

/// Whether `words` are an absolute path, a round trip, a release or a key's
/// fingerprint.
fn is_measured(words: &str) -> bool {
    let number = |words: &str| words.chars().all(|c| c.is_ascii_digit() || c == '.');
    words.starts_with('/') && !words.contains(' ')
        || words.trim_start_matches('<').strip_suffix(" ms").is_some_and(number)
        || words.split_once(" (").is_some_and(|(release, _)| number(release))
        || words.len() >= 9 && words.chars().all(|c| c.is_ascii_hexdigit() || c == ' ' || c == '…')
}

/// Whether `words` are a line of one of `commands`, or what is left of it.
fn is_of_a_command(words: &str, commands: &[&str]) -> bool {
    (words.contains(' ') || words.contains('='))
        && commands.iter().any(|command| words.split('…').all(|piece| command.contains(piece)))
}

#[cfg(test)]
mod tests;
