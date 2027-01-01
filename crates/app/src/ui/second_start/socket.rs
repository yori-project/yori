//! The running app asked over its automation socket, which only this
//! person's own programs can open.

use super::{ANSWERS_WITHIN, Answer};
use crate::automation::MAX_LINE;
use crate::paths::Paths;
use serde_json::{Value, json};
use std::io::{BufRead as _, BufReader, ErrorKind, Read as _, Write as _};
use std::os::unix::net::UnixStream;

/// Where a desktop leaves the token that lets a program it started bring a
/// window forward: on Wayland the only way to.
const TOKEN_VAR: &str = "XDG_ACTIVATION_TOKEN";

/// Ask the app at `paths`' socket for its window.
pub fn ask(paths: &Paths) -> Answer {
    match UnixStream::connect(paths.socket()) {
        Ok(stream) => answer_of(ask_over(stream)),
        Err(_) => Answer::Nobody,
    }
}

fn ask_over(mut stream: UnixStream) -> std::io::Result<String> {
    stream.set_read_timeout(Some(ANSWERS_WITHIN))?;
    stream.set_write_timeout(Some(ANSWERS_WITHIN))?;
    writeln!(stream, "{}", json!({"cmd": "raise", "token": std::env::var(TOKEN_VAR).ok()}))?;
    let mut reply = String::new();
    BufReader::new(stream.take(MAX_LINE as u64)).read_line(&mut reply)?;
    Ok(reply)
}

pub(super) fn answer_of(reply: std::io::Result<String>) -> Answer {
    let reply = match reply {
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Answer::None,
        // It ended before it answered.
        Err(_) => return Answer::Closing,
        Ok(reply) if reply.is_empty() => return Answer::Closing,
        Ok(reply) => serde_json::from_str::<Value>(&reply).unwrap_or_default(),
    };
    match (reply["ok"] == true, reply["closing"] == true) {
        (true, _) => Answer::Raised,
        (false, true) => Answer::Closing,
        // One from before `raise`, say.
        (false, false) => Answer::None,
    }
}

/// The socket says whether the app runs; its windows needn't.
pub fn mark(_: &winit::window::Window, _: &Paths, _running: bool) {}
