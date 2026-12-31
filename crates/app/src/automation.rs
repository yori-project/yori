//! The automation socket: `YORI_APP_HOME/app.sock`, mode
//! 0600 in a 0700 folder, so only this user reaches it (the same trust as
//! the daemon's Owner socket). One JSON request a line, one JSON reply a
//! line:
//!
//! - `{"cmd": "layouts"}`: the window's layout, available names and authoring paths.
//! - `{"cmd": "check-layout", "text": "..."}` (or `name`): validate without switching.
//! - `{"cmd": "state"}`: what the window shows (`model::state`).
//! - `{"cmd": "do", "command": "pane.split-right", "args": []}`: any
//!   command by its id, as Jump anywhere runs it.
//! - `{"cmd": "shot", "path": "/abs/file.png", "pane": "p2"}`: a PNG drawn
//!   offscreen, of the window or one pane (`path` optional).
//! - `{"cmd": "input", "events": [...]}`: keys, text and pointer events,
//!   delivered to the same code the OS's events reach, never through the
//!   OS (`ui::input` lists them).
//! - `{"cmd": "quit"}`: what closing the window does.
//! - `{"cmd": "raise", "token": "…"}`: the front window comes forward, for a
//!   second start (`ui::second_start`); `token` is a desktop's leave for it.
//!
//! Always on, and never the only way to do something a person can do.
//! Each connection waits for one reply before the next request. Layout checks
//! stay on that thread. Other requests run on the window's event loop. A line
//! over its limit gets one error reply (the rest of it, up to
//! its newline, is read and dropped), as does one that isn't UTF-8 or
//! JSON; the connection carries on. At most [`MAX_CONNECTIONS`] are served
//! at once; one more is told so and closed. The [`Server`] owns its
//! threads, and stops them when dropped.

use serde_json::Value;
#[cfg(unix)]
use std::io::{BufReader, Write as _};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
#[cfg(unix)]
use std::sync::{Arc, Mutex};
#[cfg(unix)]
use std::thread::JoinHandle;
#[cfg(unix)]
use std::time::Duration;

/// A request, with where its reply goes.
pub struct Request {
    /// The request as sent.
    pub body: Value,
    /// Where the reply goes: one JSON value.
    pub reply: mpsc::Sender<Value>,
}

/// The longest a request may take on the event loop before its reply says so.
#[cfg(unix)]
const REPLY_WITHIN: Duration = Duration::from_secs(30);

/// The longest ordinary request in bytes.
pub const MAX_LINE: usize = 1 << 20;

/// JSON quoting can double a layout's bytes. Leave room for the envelope.
#[cfg(unix)]
const MAX_CHECK_LINE: usize = 2 * crate::model::layouts::MAX_FILE as usize + 1024;

/// The most connections served at once.
pub const MAX_CONNECTIONS: usize = 16;

/// Why the socket couldn't be opened.
#[derive(Debug)]
pub enum OpenError {
    /// Another app already answers there: one window per app.
    Running(PathBuf),
    /// Anything else.
    Io(std::io::Error),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Running(path) => write!(f, "Yori is already running (its socket {} answers)", path.display()),
            OpenError::Io(e) => write!(f, "opening the automation socket: {e}"),
        }
    }
}

#[cfg(unix)]
type Connections = Arc<Mutex<Vec<(UnixStream, JoinHandle<()>)>>>;

/// The socket and its threads: dropping it stops them and removes the socket.
#[cfg(unix)]
pub struct Server {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    listener: Option<JoinHandle<()>>,
    connections: Connections,
}

/// No-op automation server handle on platforms without Unix automation sockets.
#[cfg(not(unix))]
pub struct Server;

/// Open the socket at `path` (its folder already private) and serve it on
/// threads of its own, handing each request to `deliver` (`false`: the
/// app is closing).
#[cfg(unix)]
pub fn serve(path: &Path, deliver: impl Fn(Request) -> bool + Send + Sync + 'static) -> Result<Server, OpenError> {
    if UnixStream::connect(path).is_ok() {
        return Err(OpenError::Running(path.to_path_buf()));
    }
    // Nothing answers: a socket left by an app that ended.
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path).map_err(OpenError::Io)?;
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(OpenError::Io)?;
    }
    let deliver: Arc<dyn Fn(Request) -> bool + Send + Sync> = Arc::new(deliver);
    let stop = Arc::new(AtomicBool::new(false));
    let connections: Connections = Arc::new(Mutex::new(Vec::new()));
    let (stopping, held) = (stop.clone(), connections.clone());
    let thread = std::thread::Builder::new()
        .name("yori-app-automation".into())
        .spawn(move || {
            for stream in listener.incoming() {
                if stopping.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                accept(stream, &held, deliver.clone());
            }
        })
        .map_err(OpenError::Io)?;
    Ok(Server { path: path.to_path_buf(), stop, listener: Some(thread), connections })
}

#[cfg(unix)]
fn accept(mut stream: UnixStream, connections: &Connections, deliver: Arc<dyn Fn(Request) -> bool + Send + Sync>) {
    let mut held = connections.lock().unwrap();
    let (done, running): (Vec<_>, Vec<_>) = held.drain(..).partition(|(_, t)| t.is_finished());
    *held = running;
    for (_, thread) in done {
        let _ = thread.join();
    }
    if held.len() >= MAX_CONNECTIONS {
        let reply = error(&format!("too many connections (at most {MAX_CONNECTIONS})"));
        let _ = writeln!(stream, "{reply}");
        return;
    }
    let Ok(handle) = stream.try_clone() else { return };

    let spawned = std::thread::Builder::new()
        .name("yori-app-automation-conn".into())
        .spawn(move || connection(stream, &*deliver));
    if let Ok(thread) = spawned {
        held.push((handle, thread));
    }
}

#[cfg(not(unix))]
/// On non-Unix platforms (Windows M9e), the automation socket is not started.
pub fn serve(_path: &Path, _deliver: impl Fn(Request) -> bool + Send + Sync + 'static) -> Result<Server, OpenError> {
    Ok(Server)
}

#[cfg(unix)]
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wake the listener so it sees the stop.
        let _ = UnixStream::connect(&self.path);
        if let Some(thread) = self.listener.take() {
            let _ = thread.join();
        }
        let connections: Vec<_> = self.connections.lock().unwrap().drain(..).collect();
        for (stream, thread) in connections {
            let _ = stream.shutdown(std::net::Shutdown::Both);
            let _ = thread.join();
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

/// What reading a line found.
#[cfg(unix)]
enum Line {
    /// The connection ended.
    End,
    /// A whole line (without its newline).
    Whole(Vec<u8>),
    /// A line longer than [`MAX_CHECK_LINE`], read to its end and dropped.
    TooLong,
}

#[cfg(unix)]
fn read_line(reader: &mut impl std::io::BufRead) -> std::io::Result<Line> {
    let mut line = Vec::new();
    let mut too_long = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok(match (too_long, line.is_empty()) {
                (true, _) => Line::TooLong,
                (false, true) => Line::End,
                (false, false) => Line::Whole(line),
            });
        }
        let (part, newline) = match available.iter().position(|&b| b == b'\n') {
            Some(i) => (&available[..i], Some(i + 1)),
            None => (available, None),
        };
        if !too_long {
            if line.len() + part.len() > MAX_CHECK_LINE {
                too_long = true;
                line = Vec::new();
            } else {
                line.extend_from_slice(part);
            }
        }
        let used = newline.unwrap_or(available.len());
        reader.consume(used);
        if newline.is_some() {
            return Ok(if too_long { Line::TooLong } else { Line::Whole(line) });
        }
    }
}

/// The reply to one line, as text.
#[cfg(unix)]
fn reply_to(line: Line, deliver: &dyn Fn(Request) -> bool) -> Option<Value> {
    let bytes = match line {
        Line::End => return None,
        Line::TooLong => return Some(too_long(MAX_CHECK_LINE)),
        Line::Whole(bytes) => bytes,
    };
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return Some(error("the request isn't UTF-8")),
    };
    if text.len() > MAX_LINE {
        return Some(match large_check(&text) {
            Some(body) => dispatch(body, deliver),
            None => too_long(MAX_LINE),
        });
    }
    if text.trim().is_empty() {
        return Some(Value::Null);
    }
    match serde_json::from_str::<Value>(&text) {
        Err(e) => Some(error(&format!("not JSON: {e}"))),
        Ok(body) => Some(dispatch(body, deliver)),
    }
}

#[cfg(unix)]
fn too_long(limit: usize) -> Value {
    error(&format!("the request is longer than {limit} bytes"))
}

/// Above the ordinary limit only accept a text check. Never build an arbitrary
/// JSON tree from the larger buffer.
#[cfg(unix)]
fn large_check(text: &str) -> Option<Value> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Check {
        cmd: String,
        text: String,
    }
    let request: Check = serde_json::from_str(text).ok()?;
    if request.cmd != "check-layout" {
        return None;
    }
    let mut body = serde_json::json!({"cmd": request.cmd});
    body["text"] = Value::String(request.text);
    Some(body)
}

#[cfg(unix)]
fn dispatch(body: Value, deliver: &dyn Fn(Request) -> bool) -> Value {
    let (reply, rx) = mpsc::channel();
    if !deliver(Request { body, reply }) {
        return closing();
    }
    rx.recv_timeout(REPLY_WITHIN).unwrap_or_else(|e| match e {
        mpsc::RecvTimeoutError::Timeout => error("the app didn't answer in time"),
        mpsc::RecvTimeoutError::Disconnected => closing(),
    })
}

#[cfg(unix)]
fn connection(stream: UnixStream, deliver: &dyn Fn(Request) -> bool) {
    let Ok(writer) = stream.try_clone() else { return };
    let mut writer = std::io::BufWriter::new(writer);
    let mut reader = BufReader::new(stream);
    loop {
        let Ok(line) = read_line(&mut reader) else { return };
        let Some(reply) = reply_to(line, deliver) else { return };
        if reply.is_null() {
            continue;
        }
        if writeln!(writer, "{reply}").and_then(|_| writer.flush()).is_err() {
            return;
        }
    }
}

/// A reply that says what went wrong.
pub fn error(why: &str) -> Value {
    serde_json::json!({"ok": false, "error": why})
}

/// The reply of an app that is closing, told apart from any other `error`: a
/// second start waits for it to end.
pub fn closing() -> Value {
    serde_json::json!({"ok": false, "closing": true, "error": "the app is closing"})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replies(input: &[u8]) -> Vec<Value> {
        let mut reader = std::io::BufReader::with_capacity(4096, input);
        let deliver = |r: Request| r.reply.send(serde_json::json!({"ok": true, "echo": r.body})).is_ok();
        let mut out = Vec::new();
        while let Some(v) = reply_to(read_line(&mut reader).unwrap(), &deliver) {
            if !v.is_null() {
                out.push(v);
            }
        }
        out
    }

    #[test]
    fn a_line_too_long_gets_one_error_and_the_next_line_is_answered() {
        let mut input = vec![b'x'; MAX_CHECK_LINE + 1];
        input.extend_from_slice(b"\n{\"cmd\":\"state\"}\n");
        let r = replies(&input);
        assert_eq!(r.len(), 2, "{r:?}");
        assert!(r[0]["error"].as_str().unwrap().contains("longer than"), "{r:?}");
        assert_eq!(r[1]["echo"]["cmd"], "state");
    }

    #[test]
    fn only_text_checks_get_the_larger_envelope() {
        let padding = " ".repeat(MAX_LINE);
        let lines = format!(
            "{{\"cmd\":\"state\"{padding}}}\n{{\"text\":\"{padding}\",\"cmd\":\"check-layout\"}}\n{{\"cmd\":\"state\"}}\n"
        );
        let replies = replies(lines.as_bytes());
        assert_eq!(replies[0], too_long(MAX_LINE));
        assert_eq!(replies[1]["echo"]["text"], padding);
        assert_eq!(replies[2]["echo"]["cmd"], "state");
    }

    #[test]
    fn bad_utf8_and_bad_json_are_answered_and_the_connection_carries_on() {
        let r = replies(b"\xff\xfe{}\nnot json\n\n{\"cmd\":\"quit\"}");
        assert_eq!(r.len(), 3, "{r:?}");
        assert_eq!(r[0]["error"], "the request isn't UTF-8");
        assert!(r[1]["error"].as_str().unwrap().starts_with("not JSON"), "{r:?}");
        assert_eq!(r[2]["echo"]["cmd"], "quit");
    }

    #[test]
    fn an_app_that_ends_before_it_reads_a_request_is_closing() {
        let request = || Line::Whole(b"{\"cmd\":\"raise\"}".to_vec());
        for deliver in [|_: Request| false, |_: Request| true] {
            assert_eq!(reply_to(request(), &deliver).unwrap()["closing"], true);
        }
    }
}
