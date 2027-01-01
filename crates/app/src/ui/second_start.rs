//! Opening Yori while it already runs, as this person, on this folder: the
//! running app's front window comes forward and this start ends. A start
//! while the last app is closing waits for it instead, and then opens; so
//! what the running app says tells the two apart.

use super::shutdown::CLOSES_WITHIN;
use super::{App, notify};
use crate::automation;
use crate::model::persist::StateLock;
use crate::paths::Paths;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

#[cfg(all(unix, not(target_os = "macos")))]
mod startup_notice;
#[cfg(unix)]
#[path = "second_start/socket.rs"]
mod system;
#[cfg(windows)]
#[path = "second_start/windows.rs"]
mod system;

/// The longest a running app may take to answer: it does at its next turn,
/// or once it has started, which takes a second or two on a slow machine.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

/// How often a start that waits tries again.
const TRY_EVERY: Duration = Duration::from_millis(25);

/// The longest activation token read: a desktop's are far shorter.
const TOKEN_MAX: usize = 1024;

/// What a start comes to.
pub(super) enum Start {
    /// The folder is this app's.
    Opens(StateLock),
    /// Another app has it, and its window came forward.
    IsRunning,
    /// Another app has it, and says nothing.
    NotAnswering,
}

/// What asking the running app for its window comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// It came forward.
    Raised,
    /// It is closing.
    Closing,
    /// No app can be asked: none runs, or one that is starting or has
    /// nearly ended.
    Nobody,
    /// It said nothing, or nothing that this release understands.
    None,
}

/// Open here, or have the app that runs already come forward.
pub(super) fn start(paths: &Paths) -> Start {
    let start = settle(|| StateLock::take(&paths.app_home), || system::ask(paths), CLOSES_WITHIN);
    #[cfg(all(unix, not(target_os = "macos")))]
    if matches!(start, Start::IsRunning)
        && let Err(why) = startup_notice::complete()
    {
        eprintln!("yori-app: couldn't tell the desktop that Yori has started: {why}");
    }
    start
}

/// Try to `lock` and `ask` until one of them settles it, for at most `wait`.
/// The app is asked even with the folder locked: where it can't be, or by a
/// version from before the lock, another may run all the same.
fn settle(lock: impl Fn() -> Option<StateLock>, ask: impl Fn() -> Answer, wait: Duration) -> Start {
    let started = Instant::now();
    let mut held = None;
    loop {
        held = held.or_else(&lock);
        match (ask(), held.take()) {
            (Answer::Raised, _) => return Start::IsRunning,
            (Answer::None, _) => return Start::NotAnswering,
            (Answer::Nobody, Some(lock)) => return Start::Opens(lock),
            (Answer::Nobody | Answer::Closing, _) if started.elapsed() >= wait => return Start::NotAnswering,
            (Answer::Nobody | Answer::Closing, lock) => held = lock,
        }
        std::thread::sleep(TRY_EVERY);
    }
}

impl App {
    /// The front window comes forward for a second start, by the token its
    /// desktop gave it, if any. An app that opens in the background, as every
    /// test's does, says yes and stays there.
    pub(super) fn raise_answer(&mut self, body: &Value) -> Value {
        if self.is_closing() {
            return automation::closing();
        }
        self.raises += 1;
        self.raised = Some(self.ui_current);
        let token = body["token"].as_str().filter(|t| t.len() <= TOKEN_MAX);
        if let Some(s) = self.ui().surface.as_ref().filter(|_| !self.background)
            && let Err(why) = notify::raise(&s.window, token)
        {
            eprintln!("yori-app: couldn't bring the window forward: {why}");
        }
        json!({"ok": true})
    }

    /// Whether the app is on its way out.
    fn is_closing(&self) -> bool {
        self.quitting || self.quit_asked || self.quit_since.is_some()
    }

    /// Let a second start find this app's windows, or no longer once it is
    /// closing, where it goes by them.
    pub(super) fn show_second_starts(&self) {
        for s in self.wins.values().filter_map(|ui| ui.surface.as_ref()) {
            system::mark(&s.window, &self.paths, !self.is_closing());
        }
    }
}

#[cfg(test)]
mod tests;
