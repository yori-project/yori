//! An app person's app: the real `yori-app` binary, run
//! with the home of the machine the person is at as its `YORI_HOME` (so
//! its device key and trust store are that machine's, and the machines it
//! dials are dialed through the run's links, as CLI people's are), and
//! scratch `YORI_APP_HOME`, `YORI_CONFIG_HOME`, `HOME` and XDG folders of
//! its own under the run's scratch root. It opens its window in the
//! background (`YORI_APP_BACKGROUND=1`) on the run's display server
//! (`crate::display`), in a place of its own, and is driven only through
//! its automation socket, with the client the smoke checks use
//! (`yori-automation`), never through the OS.
//!
//! Each app is started directly, never through the OS's launcher, as the
//! leader of a process group of its own that the watchdog guards (it kills
//! the group if the harness dies). The run ends it as closing its window
//! does (`quit`), and kills its group if it hasn't ended a few seconds
//! later. It can't start a daemon of its own: the `yori` it is given
//! (`YORI_APP_YORI`) is a stand-in that refuses, so with its machine's
//! daemon down it says the daemon can't be reached, as an app with no
//! `yori` installed does. Only `yori connect` (Add a machine's SSH
//! install) goes on to the run's `yori`, with the run's ssh
//! (`YORI_SSH`), as a CLI person's does: it runs in a terminal the
//! machine's daemon started, whose environment is the daemon's.
//!
//! The socket has no events, so a wait asks for `state` again every
//! [`POLL`] until its condition holds or its time is up, as the smoke
//! checks do.

mod evidence;
mod files;
mod launch;
mod stopping;

use crate::display::Display;
use anyhow::{Context as _, Result, anyhow};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Child;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use yori_automation::{AppSocket, state};
use yori_scenario::AppRecord;
use yori_scenario::Machine;
use yori_scenario::Tracker;
use yori_scenario::has_exited;

/// The test catalog every app is given (`YORI_TEST_CATALOG`): the stand-in
/// agent on every machine's `PATH` (`stand_ins::FAKE_AGENT`), after the shipped
/// catalog, with both of a conversation's forms, and the one a story puts
/// there itself (`PROMPTED_AGENT`), which takes a prompt as it starts.
pub const TEST_CATALOG: &str = r##"[[program]]
id = "yori-fake-agent"
name = "yori-fake-agent"
kind = "agent"
match = ["yori-fake-agent"]
detect = "yori-fake-agent"
start = ["yori-fake-agent"]
conversation = ["--session-id", "{conversation}"]
resume = ["--resume", "{conversation}"]
mark = { letters = "Y", background = "#4CC38A", foreground = "#072116" }

[[program]]
id = "yori-told-agent"
name = "yori-told-agent"
kind = "agent"
match = ["yori-told-agent"]
detect = "yori-told-agent"
start = ["yori-told-agent"]
prompt = ["--", "{prompt}"]
prompt_pad_single_word = true
mark = { letters = "P", background = "#C9A227", foreground = "#1B1503" }

[[program]]
id = "yori-fake-editor"
name = "yori-fake-editor"
kind = "editor"
match = ["yori-fake-editor"]
detect = "yori-fake-editor"
start = ["yori-fake-editor", "{folder}"]
remote = ["yori-fake-editor", "--remote", "{ssh}", "--port={port}", "{folder}"]
mark = { letters = "E", background = "#5AA9FF", foreground = "#0B1A2B" }
"##;

/// How often a wait asks the app for its `state` again.
pub(crate) const POLL: Duration = Duration::from_millis(25);

/// The most terminals one app has open.
pub const TERMINALS: usize = 12;

/// One app person's app.
pub(crate) struct App {
    person: String,
    machine: Machine,
    /// `<root>/app_<person>_<machine>`: everything of the app's own (one
    /// person's apps on two devices each have their own).
    dir: PathBuf,
    socket: AppSocket,
    display: Arc<Display>,
    tracker: Tracker,
    /// What it is started with beside every other app's environment.
    environment: Mutex<BTreeMap<&'static str, String>>,
    /// The program it is, where that isn't the app under test.
    program: Mutex<Option<PathBuf>>,
    /// The running app, if it is open.
    child: Mutex<Option<Child>>,
    /// The last `state` it gave a wait.
    last: Mutex<Option<Value>>,
    /// What it left for the report once the run failed.
    kept: Mutex<AppRecord>,
}

impl App {
    /// The machine it is at.
    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    /// Whether it is open.
    pub fn is_open(&self) -> bool {
        // Never reaped here: its pid, and its group's id, stay ours until
        // the watchdog has let the group go (`reap`).
        self.child.lock().unwrap().as_ref().is_some_and(|c| !has_exited(c.id()))
    }

    /// Its process id, while open.
    pub fn pid(&self) -> Option<u32> {
        self.child.lock().unwrap().as_ref().map(Child::id)
    }

    /// One request and its reply, which must say `ok` (off the runtime's threads).
    pub async fn ask(&self, request: Value) -> Result<Value> {
        let socket = self.socket.clone();
        let asked = request.clone();
        let reply = tokio::task::spawn_blocking(move || socket.ask_ok(&asked)).await?;
        reply.map_err(|e| anyhow!("{}'s app, asked {request}: {e}", self.person))
    }

    /// What the window shows now.
    pub async fn state(&self) -> Result<Value> {
        let s = self.ask(json!({"cmd": "state"})).await?;
        *self.last.lock().unwrap() = Some(s.clone());
        Ok(s)
    }

    /// Run a command by its id.
    pub async fn run(&self, command: &str, args: &[&str]) -> Result<Value> {
        self.ask(json!({"cmd": "do", "command": command, "args": args})).await
    }

    /// Set `key` to `value` (as TOML writes it) in the app's
    /// `settings.toml`, as a person editing it by hand does.
    pub fn sets_setting(&self, key: &str, value: &str) -> Result<()> {
        let file = self.dir.join("config").join("settings.toml");
        let mut text = std::fs::read_to_string(&file).context("reading the app's settings")?;
        text.push_str(&format!("{key} = {value}\n"));
        std::fs::write(&file, text).context("writing the app's settings")
    }

    /// Send input events.
    pub async fn input(&self, events: Value) -> Result<()> {
        self.ask(json!({"cmd": "input", "events": events})).await.map(|_| ())
    }

    /// Click the middle of a `state` rectangle.
    pub async fn click(&self, rect: &Value) -> Result<()> {
        let (x, y) = yori_automation::centre(rect).ok_or_else(|| anyhow!("not a rectangle: {rect}"))?;
        self.input(json!([{"type": "pointer", "action": "click", "x": x, "y": y}])).await
    }

    /// Wait up to `within` until `check` finds what it looks for in the
    /// state; on timeout, `Err` with what the app showed instead.
    pub async fn until<T>(&self, within: Duration, check: impl Fn(&Value) -> Option<T>) -> Result<T, String> {
        let started = Instant::now();
        loop {
            match self.state().await {
                Ok(s) => {
                    if let Some(found) = check(&s) {
                        return Ok(found);
                    }
                    if started.elapsed() >= within {
                        return Err(format!(
                            "still not so after {}; the app showed:\n{}",
                            yori_scenario::secs(within),
                            indent(&state::summary(&s))
                        ));
                    }
                }
                Err(e) => {
                    if !self.is_open() {
                        return Err(format!("the app ended ({e:#}); it said:\n{}", self.log_tail()));
                    }
                    if started.elapsed() >= within {
                        return Err(format!("{e:#}"));
                    }
                }
            }
            tokio::time::sleep(POLL).await;
        }
    }
}

fn indent(text: &str) -> String {
    text.lines().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n")
}
