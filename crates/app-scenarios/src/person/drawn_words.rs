//! The words an app person's window draws, each with where it came from
//! (`state`'s `texts`, which only a harness build answers).

use crate::app::App;
use crate::person::at_app::TheirApp as _;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use yori_scenario::{CHECK_TIMEOUT, Person, poll};

/// What Japanese never starts a line with.
const CLOSING_MARKS: &[char] = &['。', '、', '」', '』', '）', '！', '？', '・', 'ー', 'っ', 'ッ', 'ゃ', 'ャ'];

/// The fields of `state` that hold what people, programs and systems named,
/// and never words of Yori's own: those would hide a text no pack has.
const NAMED: &[&str] = &[
    "name",
    "session_name",
    "machine_name",
    "folder",
    "folder_short",
    "path",
    "file",
    "base",
    "command",
    "key",
    "shown",
    "fingerprint",
];

/// What is the same in every language: Yori's name, its version and its
/// mark's letter; keys, commands and settings; how a setting is written; and
/// languages by their own names.
const AS_WRITTEN: &[&str] = &[
    "Yori",
    "yori",
    "y",
    concat!("v", env!("CARGO_PKG_VERSION")),
    "sh",
    "Aa",
    "esc",
    "yori pair",
    "yori pair --nearby",
    "user@host",
    "network.relay",
    "config.toml",
    "name",
    "off",
    "English",
    "en",
    "日本語",
    "ja",
    // The branch a folder with no other is compared with.
    "main",
];

/// An app person and where their window's words came from.
pub trait DrawnWordSteps {
    /// They see the view that draws the message `message`, or any whose name
    /// starts so. All of the window's words are a language pack's or names,
    /// and each of Yori's own cut short has the rest in its tooltip.
    fn sees_only_pack_words(&self, view: &str, message: &str) -> impl Future<Output = Result<()>> + Send;

    /// No line their window draws starts with a mark that closes one.
    fn sees_no_line_start_with_a_closing_mark(&self) -> impl Future<Output = Result<()>> + Send;
}

impl DrawnWordSteps for Person {
    async fn sees_only_pack_words(&self, view: &str, message: &str) -> Result<()> {
        let app = self.app()?;
        let looks = poll(CHECK_TIMEOUT, || async {
            let s = drawn(app).await?;
            let texts = texts(&s);
            if !texts.iter().flat_map(|text| parts(text)).any(|part| is_message(part, message)) {
                return Err(format!("no {message:?} is drawn, but {:?}", messages(texts)));
            }
            let named = named(&s);
            let wrong: Vec<String> = texts.iter().filter_map(|text| wrong_with(text, &named)).collect();
            if wrong.is_empty() { Ok(()) } else { Err(wrong.join("\n")) }
        });
        self.step(format!("sees only words of the language's in {view}"), async {
            looks.await.map_err(|seen| anyhow!("{seen}"))
        })
        .await
    }

    async fn sees_no_line_start_with_a_closing_mark(&self) -> Result<()> {
        let app = self.app()?;
        let looks = poll(CHECK_TIMEOUT, || async {
            let s = drawn(app).await?;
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

/// `text` and, all the way down, the values put into it.
fn parts(text: &Value) -> Vec<&Value> {
    let values = text["values"].as_array().into_iter().flatten().flat_map(parts);
    std::iter::once(text).chain(values).collect()
}

fn is_message(part: &Value, start: &str) -> bool {
    part["message"].as_str().is_some_and(|name| name.starts_with(start))
}

fn messages(texts: &[Value]) -> Vec<&str> {
    texts.iter().flat_map(parts).filter_map(|part| part["message"].as_str()).collect()
}

/// What `state` says people, programs and systems named.
fn named(s: &Value) -> Vec<String> {
    match s {
        Value::Object(fields) => fields
            .iter()
            .filter(|(key, _)| !["texts", "buttons"].contains(&key.as_str()))
            .flat_map(|(key, value)| match value.as_str() {
                Some(words) if NAMED.contains(&key.as_str()) => vec![words.to_string()],
                _ => named(value),
            })
            .collect(),
        Value::Array(all) => all.iter().flat_map(named).collect(),
        _ => Vec::new(),
    }
}

/// What is wrong with `text`: words from nowhere, or Yori's own cut with nothing that
/// says the rest.
fn wrong_with(text: &Value, named: &[String]) -> Option<String> {
    let unknown =
        |part: &&Value| part["from"] == "theirs" && !is_known(part["text"].as_str().unwrap_or_default(), named);
    if let Some(part) = parts(text).into_iter().find(unknown) {
        return Some(format!("{} is no language's and no name, in {}", part["text"], text["text"]));
    }
    (text["from"] == "message" && text["cut"] == true && text["tooltip"] != true)
        .then(|| format!("{} is cut, and nothing says the rest", text["text"]))
}

/// Whether `words` are the same in every language: no letters, keys, what
/// Yori writes as it is, or a name of `named`, what is left of one
/// cut short, or one in capitals or its initials.
fn is_known(words: &str, named: &[String]) -> bool {
    // A terminal is its session's name and a number.
    let words = match words.rsplit_once('/') {
        Some((session, number)) if number.parse::<u32>().is_ok() => session,
        _ => words,
    };
    let of_a_name =
        |name: &String| words.split('…').all(|piece| name.contains(piece)) || name.to_uppercase().starts_with(words);
    !words.contains(char::is_alphabetic)
        || words.starts_with("Ctrl+")
        || words.starts_with(['⌃', '⌥', '⇧', '⌘'])
        || AS_WRITTEN.contains(&words)
        || named.iter().any(of_a_name)
}
