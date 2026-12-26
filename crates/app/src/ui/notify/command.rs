//! Linux's notifications through `notify-send` (or the harness's stand-in),
//! one waiting process a notification shown, withdrawn by a signal. Its own
//! module as the one backend that runs a program.

use super::Heard;
use crate::model::workspace::Note;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// `notify-send` (or the harness's stand-in), one waiting process a
/// notification shown.
pub(super) struct Command {
    pub(super) program: PathBuf,
    pub(super) stand_in: bool,
    /// Each notification shown, by the model's number.
    pub(super) running: BTreeMap<u64, Waiting>,
    /// Each terminal's last notification that couldn't be closed (shown
    /// without actions, as Ubuntu confines `notify-send`), by the
    /// desktop's id: the next for that terminal replaces it, so they never
    /// pile up.
    pub(super) stuck: BTreeMap<String, String>,
    pub(super) tell: Arc<dyn Fn(Heard) + Send + Sync>,
}

/// A terminal, as [`Command::stuck`] keeps it.
fn terminal_of(note: &Note) -> String {
    format!("{}/{}", note.machine.as_str(), note.about.as_str())
}

/// One waiting `notify-send`.
pub(super) struct Waiting {
    pid: u32,
    /// Its notification's terminal ([`terminal_of`]).
    terminal: String,
    run: Arc<Mutex<Run>>,
}

/// What its thread and the window both know of one waiting `notify-send`.
#[derive(Default)]
struct Run {
    /// The id it printed (`--print-id`), once it has.
    id: Option<String>,
    /// Its output has ended: it is about to be reaped, and is never
    /// signalled from then on (its pid may be another's after).
    done: bool,
    /// The app ended it (withdrawn or replaced): nothing to tell.
    ended: bool,
    /// It showed its notification without actions and ended: it can't be
    /// clicked or closed.
    no_actions: bool,
}

/// `text` as a notification's body, which notification servers may read
/// as markup (`body-markup`): an agent's words shown as written, never
/// read as markup.
pub(super) fn plain(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// What `notify-send` prints when the notification server can't take
/// actions (or, as Ubuntu confines it, it may not ask): it shows the
/// notification, but no click comes back and it can't be withdrawn.
const NO_ACTIONS: &str = "Actions are not supported";

impl Command {
    pub(super) fn show(&mut self, note: &Note, replaces: Option<u64>) -> Result<(), String> {
        let old = replaces.and_then(|r| self.running.remove(&r));
        let stuck = self.stuck.remove(&terminal_of(note));
        let old_id = old.as_ref().and_then(|w| w.run.lock().unwrap().id.clone()).or(stuck);
        let mut args: Vec<String> =
            vec!["--app-name=Yori".into(), "--print-id".into(), format!("--action=default={}", note.opens)];
        if let Some(id) = &old_id {
            args.push(format!("--replace-id={id}"));
        }
        args.push("--activation-token-fd=3".into());
        args.push("--".into());
        args.push(note.title.clone());
        args.push(plain(&note.body));
        let started = self.start(note, &args);
        // The one it replaced: its waiter ends, leaving its notification
        // (now this one) shown; with no id to replace it by, or when this
        // one couldn't be shown, it is closed.
        if let Some(old) = old {
            let leave = old_id.is_some() && started.is_ok();
            signal(&old, if leave { libc::SIGTERM } else { libc::SIGINT });
        }
        let waiting = started?;
        self.running.insert(note.id, waiting);
        Ok(())
    }

    pub(super) fn withdraw(&mut self, id: u64) {
        if let Some(w) = self.running.remove(&id) {
            let r = w.run.lock().unwrap();
            if let (true, Some(desktop)) = (r.no_actions, r.id.clone()) {
                drop(r);
                self.stuck.insert(w.terminal.clone(), desktop);
                return;
            }
            drop(r);
            signal(&w, libc::SIGINT);
        }
    }

    /// Run the program for notification `id`, and wait for it on a thread
    /// of its own.
    fn start(&self, note: &Note, args: &[String]) -> Result<Waiting, String> {
        let id = note.id;
        let name = if self.stand_in { "the notifications' stand-in" } else { "notify-send" };
        let (out, out_writer) = std::io::pipe().map_err(|e| format!("couldn't run {name}: {e}"))?;
        let err_writer = out_writer.try_clone().map_err(|e| format!("couldn't run {name}: {e}"))?;
        let (token, token_writer) = std::io::pipe().map_err(|e| format!("couldn't run {name}: {e}"))?;
        let mut command = std::process::Command::new(&self.program);
        command.args(args).stdin(std::process::Stdio::null()).stdout(out_writer).stderr(err_writer);
        {
            use std::os::fd::AsRawFd as _;
            use std::os::unix::process::CommandExt as _;
            let fd = token_writer.as_raw_fd();
            // SAFETY: only dup2 and fcntl, which are async-signal-safe,
            // between fork and exec: the token's pipe becomes the child's
            // fd 3, open across exec (dup2 clears close-on-exec; when it is
            // fd 3 already, fcntl does).
            unsafe {
                command.pre_exec(move || {
                    let done = if fd == 3 { libc::fcntl(3, libc::F_SETFD, 0) } else { libc::dup2(fd, 3) };
                    if done == -1 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
        let mut child = command.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => format!("{name} isn't installed, so no notification shows"),
            _ => format!("couldn't run {name}: {e}"),
        })?;
        // Ours closed, so each pipe ends when the program (and anything it
        // left running) has gone.
        drop(command);
        drop(token_writer);
        let run = Arc::new(Mutex::new(Run::default()));
        let waiting = Waiting { pid: child.id(), terminal: terminal_of(note), run: run.clone() };
        let tell = self.tell.clone();
        std::thread::Builder::new()
            .name("yori-app-notify".into())
            .spawn(move || {
                use std::io::{BufRead as _, Read as _};
                let (mut clicked, mut no_actions) = (false, false);
                // Read as bytes to the end, whatever it prints: the program
                // never waits on a pipe nobody drains.
                let mut out = std::io::BufReader::new(out);
                let mut bytes = Vec::new();
                while matches!(out.read_until(b'\n', &mut bytes), Ok(n) if n > 0) {
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    bytes.clear();
                    let line = text.trim();
                    let mut r = run.lock().unwrap();
                    if r.id.is_none() && !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit()) {
                        r.id = Some(line.to_string());
                        drop(r);
                        tell(Heard::Shown { id, desktop: line.to_string() });
                    } else if line == "default" {
                        clicked = true;
                    } else if line.contains(NO_ACTIONS) {
                        no_actions = true;
                        drop(r);
                        tell(Heard::Said(
                            "notify-send may not ask for actions here (the notification server, or how the system \
                             confines notify-send), so notifications can't be clicked or withdrawn"
                                .into(),
                        ));
                    }
                }
                // Its output ended: never signalled again, then reaped.
                let ended = {
                    let mut r = run.lock().unwrap();
                    r.done = true;
                    r.no_actions = no_actions && !clicked;
                    r.ended
                };
                let _ = child.wait();
                // Shown without actions, it ended at once and stays shown:
                // nothing went, and the next for its terminal replaces it
                // by its id.
                if ended || no_actions && !clicked {
                    return;
                }
                // Written before the action (notify-send 0.8), when the
                // notification server gave one.
                let mut text = String::new();
                let _ = token.take(4096).read_to_string(&mut text);
                let token = Some(text.trim().to_string()).filter(|t| !t.is_empty());
                tell(if clicked { Heard::Clicked { id, token } } else { Heard::Gone { id } });
            })
            .map_err(|e| format!("couldn't wait for {name}: {e}"))?;
        Ok(waiting)
    }
}

/// Signal a waiting `notify-send`, unless it has gone already.
fn signal(w: &Waiting, signal: i32) {
    let mut r = w.run.lock().unwrap();
    if r.done {
        return;
    }
    r.ended = true;
    // SAFETY: a plain kill(2) of our own child, not yet reaped (its thread
    // reaps it only after `done`, set under this lock).
    unsafe { libc::kill(w.pid as libc::pid_t, signal) };
}
