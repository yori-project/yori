//! The app's automation socket from outside: the client
//! that the smoke checks (`crates/app/tests/smoke.rs`) and
//! the scenario harness's app people both use, and readers
//! for what its `state` says.
//!
//! The socket is `YORI_APP_HOME/app.sock`: one JSON request a line, one
//! JSON reply a line (`crates/app/src/automation.rs` says what each
//! request does). Every call here opens a connection of its own, sends one
//! request and reads its reply, waiting at most [`AppSocket::timeout`]. It
//! is blocking: async code calls it off its runtime's threads.

#![warn(missing_docs)]

use serde_json::{Value, json};
#[cfg(unix)]
use std::io::{BufRead as _, BufReader, Write as _};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub mod texts;

/// How long a reply may take by default: longer than the 30 s the app
/// gives a request on its event loop before it says it didn't answer.
pub const REPLY_WITHIN: Duration = Duration::from_secs(40);

/// Why a request got no good reply.
#[derive(Debug)]
pub enum Error {
    /// Nothing answers at the socket (the app isn't running, or hasn't
    /// opened it yet).
    Unreachable(std::io::Error),
    /// The connection broke, or the reply didn't come in time.
    Io(std::io::Error),
    /// The reply wasn't one JSON value.
    BadReply(String),
    /// The app answered `{"ok": false, "error": ...}`: what it said.
    Refused(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unreachable(e) => write!(f, "the app's automation socket doesn't answer: {e}"),
            Error::Io(e) => write!(f, "talking to the app: {e}"),
            Error::BadReply(why) => write!(f, "the app's reply wasn't JSON: {why}"),
            Error::Refused(why) => write!(f, "the app said: {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// The automation socket of one app.
#[derive(Debug, Clone)]
pub struct AppSocket {
    path: PathBuf,
    /// How long a reply may take.
    pub timeout: Duration,
}

impl AppSocket {
    /// The socket at `path` (`YORI_APP_HOME/app.sock`).
    pub fn new(path: impl Into<PathBuf>) -> AppSocket {
        AppSocket { path: path.into(), timeout: REPLY_WITHIN }
    }

    /// The socket of the app whose `YORI_APP_HOME` is `app_home`.
    pub fn in_app_home(app_home: &Path) -> AppSocket {
        AppSocket::new(app_home.join("app.sock"))
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether something answers there now.
    pub fn answers(&self) -> bool {
        #[cfg(unix)]
        {
            UnixStream::connect(&self.path).is_ok()
        }
        #[cfg(not(unix))]
        {
            false
        }
    }

    /// One request and its reply, as the app gave it (`ok` true or not).
    pub fn ask(&self, request: &Value) -> Result<Value, Error> {
        #[cfg(unix)]
        {
            let stream = UnixStream::connect(&self.path).map_err(Error::Unreachable)?;
            stream.set_read_timeout(Some(self.timeout)).map_err(Error::Io)?;
            stream.set_write_timeout(Some(self.timeout)).map_err(Error::Io)?;
            let mut writer = stream.try_clone().map_err(Error::Io)?;
            writeln!(writer, "{request}").map_err(Error::Io)?;
            let mut line = String::new();
            BufReader::new(stream).read_line(&mut line).map_err(Error::Io)?;
            if line.is_empty() {
                return Err(Error::Io(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "the app closed the connection without a reply",
                )));
            }
            serde_json::from_str(&line).map_err(|e| Error::BadReply(format!("{line:?}: {e}")))
        }
        #[cfg(not(unix))]
        {
            let _ = request;
            Err(Error::Unreachable(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "automation sockets are not supported on this platform",
            )))
        }
    }

    /// [`AppSocket::ask`], and the reply only if it says `ok`.
    pub fn ask_ok(&self, request: &Value) -> Result<Value, Error> {
        let reply = self.ask(request)?;
        if reply["ok"] == true {
            return Ok(reply);
        }
        let why = reply["error"].as_str().map(str::to_string).unwrap_or_else(|| reply.to_string());
        Err(Error::Refused(why))
    }

    /// What the window shows now (`{"cmd": "state"}`).
    pub fn state(&self) -> Result<Value, Error> {
        self.ask_ok(&json!({"cmd": "state"}))
    }

    /// Run a command by its id, as Jump anywhere runs it (`{"cmd": "do"}`).
    pub fn run(&self, command: &str, args: &[&str]) -> Result<Value, Error> {
        self.ask_ok(&json!({"cmd": "do", "command": command, "args": args}))
    }

    /// Keys, text and pointer events (`{"cmd": "input"}`; the app's
    /// `ui/input.rs` lists them).
    pub fn input(&self, events: Value) -> Result<(), Error> {
        self.ask_ok(&json!({"cmd": "input", "events": events})).map(|_| ())
    }

    /// Type `text`: each character a key that types it (`\n` and `\r` are Enter).
    pub fn type_text(&self, text: &str) -> Result<(), Error> {
        self.input(json!([{"type": "text", "text": text}]))
    }

    /// Press a key as `keys.toml` writes it (`cmd-d`, `Enter`).
    pub fn key(&self, key: &str) -> Result<(), Error> {
        self.input(json!([{"type": "key", "key": key}]))
    }

    /// Click the middle of `rect` (a `state` rectangle: `x`, `y`, `width`, `height`).
    pub fn click(&self, rect: &Value) -> Result<(), Error> {
        let (x, y) = centre(rect).ok_or_else(|| Error::BadReply(format!("not a rectangle: {rect}")))?;
        self.input(json!([{"type": "pointer", "action": "click", "x": x, "y": y}]))
    }

    /// A PNG of the window (or of `pane`) written to `path`, drawn offscreen.
    pub fn shot(&self, path: &Path, pane: Option<&str>) -> Result<(), Error> {
        let mut request = json!({"cmd": "shot", "path": path});
        if let Some(pane) = pane {
            request["pane"] = json!(pane);
        }
        self.ask_ok(&request).map(|_| ())
    }

    /// What closing the window does (`{"cmd": "quit"}`).
    pub fn quit(&self) -> Result<(), Error> {
        self.ask_ok(&json!({"cmd": "quit"})).map(|_| ())
    }
}

/// The middle of a `state` rectangle.
pub fn centre(rect: &Value) -> Option<(f64, f64)> {
    let (x, y, w, h) = (rect["x"].as_f64()?, rect["y"].as_f64()?, rect["width"].as_f64()?, rect["height"].as_f64()?);
    Some((x + w / 2.0, y + h / 2.0))
}

/// Readers for what `state` says.
pub mod state {
    use serde_json::Value;

    /// The pane with focus in the tab shown.
    pub fn focused(s: &Value) -> Option<&Value> {
        s["panes"].as_array()?.iter().find(|p| p["focused"] == true)
    }

    /// The panes of the tab shown.
    pub fn shown(s: &Value) -> Vec<&Value> {
        s["panes"].as_array().map(|a| a.iter().filter(|p| p["shown"] == true).collect()).unwrap_or_default()
    }

    /// The pane `id`.
    pub fn pane<'a>(s: &'a Value, id: &str) -> Option<&'a Value> {
        s["panes"].as_array()?.iter().find(|p| p["id"] == id)
    }

    /// Whether a pane's screen has a row that starts with `text`.
    pub fn shows(p: &Value, text: &str) -> bool {
        p["rows"].as_array().is_some_and(|rows| rows.iter().any(|r| r.as_str().is_some_and(|r| r.starts_with(text))))
    }

    /// Whether a pane's screen has a row that is exactly `text`.
    pub fn shows_line(p: &Value, text: &str) -> bool {
        p["rows"].as_array().is_some_and(|rows| rows.iter().any(|r| r == text))
    }

    /// The rows of a pane's screen now (its view, when at the bottom).
    pub fn screen_rows(p: &Value) -> Vec<String> {
        p["rows"]
            .as_array()
            .map(|r| r.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default()
    }

    /// The button (anything clickable with a label) whose label is
    /// `label`, else the first that starts with it.
    pub fn button<'a>(s: &'a Value, label: &str) -> Option<&'a Value> {
        let buttons = s["buttons"].as_array()?;
        buttons
            .iter()
            .find(|b| b["label"] == label)
            .or_else(|| buttons.iter().find(|b| b["label"].as_str().is_some_and(|l| l.starts_with(label))))
    }

    /// Every button's label.
    pub fn labels(s: &Value) -> Vec<&str> {
        s["buttons"].as_array().map(|b| b.iter().filter_map(|b| b["label"].as_str()).collect()).unwrap_or_default()
    }

    /// The state, short, for a failure: the daemon, tabs, sessions, the
    /// message and each pane with what it shows.
    pub fn summary(s: &Value) -> String {
        let panes: Vec<String> = s["panes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|p| {
                        let rows: Vec<&str> = p["rows"]
                            .as_array()
                            .map(|r| r.iter().filter_map(|x| x.as_str()).filter(|x| !x.is_empty()).collect())
                            .unwrap_or_default();
                        format!(
                            "  {} tab {} terminal {} {} focused={} driving={} driver={} note={} size={} selection={} marked={} rows={:?}",
                            p["id"],
                            p["tab"],
                            p["terminal"],
                            p["state"],
                            p["focused"],
                            p["driving"],
                            p["driver"],
                            p["note"],
                            p["size"],
                            p["selection"],
                            p["marked_text"],
                            rows
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        format!(
            "daemon {}\ntabs {}\nsessions {}\nmessage {}\npanes:\n{}",
            s["daemon"],
            s["tabs"],
            s["sidebar"]["sessions"],
            s["message"],
            panes.join("\n")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "yori-automation-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// An app stand-in that answers each line with `answer(line)`.
    fn serve(path: &Path, answer: fn(&str) -> String) -> std::thread::JoinHandle<()> {
        let listener = UnixListener::bind(path).unwrap();
        std::thread::spawn(move || {
            // `answers` connects once and sends nothing; then three requests.
            for stream in listener.incoming().take(4) {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(stream.try_clone().unwrap()).read_line(&mut line).unwrap();
                let reply = answer(line.trim());
                if !reply.is_empty() {
                    writeln!(stream, "{reply}").unwrap();
                }
            }
        })
    }

    #[test]
    fn a_request_gets_its_reply_and_a_refusal_says_why() {
        let dir = scratch();
        let path = dir.join("app.sock");
        let server =
            serve(&path, |line| match serde_json::from_str::<Value>(line).unwrap_or_default()["cmd"].as_str() {
                Some("state") => r#"{"ok": true, "panes": []}"#.into(),
                Some("do") => r#"{"ok": false, "error": "no command called `x`"}"#.into(),
                _ => String::new(),
            });
        let app = AppSocket::new(&path);
        assert!(app.answers());
        assert_eq!(app.state().unwrap()["panes"], json!([]));
        let refused = app.run("x", &[]).unwrap_err();
        assert!(matches!(&refused, Error::Refused(why) if why.contains("no command called")), "{refused}");
        // The third connection gets no reply: the connection ends without one.
        assert!(matches!(app.quit(), Err(Error::Io(_))));
        server.join().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn nothing_at_the_socket_is_unreachable() {
        let dir = scratch();
        let app = AppSocket::in_app_home(&dir);
        assert!(!app.answers());
        assert!(matches!(app.state(), Err(Error::Unreachable(_))));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn buttons_are_found_by_label_and_rectangles_have_middles() {
        let s = json!({"buttons": [
            {"label": "Go to api", "rect": {"x": 0.0, "y": 10.0, "width": 100.0, "height": 20.0}},
            {"label": "Go to api-server", "rect": {"x": 0.0, "y": 40.0, "width": 100.0, "height": 20.0}},
        ]});
        assert_eq!(state::button(&s, "Go to api").unwrap()["rect"]["y"], 10.0);
        assert_eq!(state::button(&s, "Go to api-s").unwrap()["rect"]["y"], 40.0);
        assert!(state::button(&s, "Settings").is_none());
        assert_eq!(centre(&s["buttons"][0]["rect"]), Some((50.0, 20.0)));
        assert_eq!(state::labels(&s), ["Go to api", "Go to api-server"]);
    }
}
