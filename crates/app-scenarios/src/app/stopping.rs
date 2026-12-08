//! Ending an app as closing its window does, and killing its process group
//! when it doesn't end in time.

use super::{App, POLL};
use crate::display::{signal_group, wait_exited};
use anyhow::{Result, bail};
use serde_json::json;
use std::process::Child;
use std::time::{Duration, Instant};
use yori_scenario::has_exited;

/// How long closing the window may take before the app is killed: a
/// process stopping ([`yori_scenario::PROCESS_TIMEOUT`]), which a loaded machine
/// can hold up as it can a start.
const QUITS_WITHIN: Duration = yori_scenario::PROCESS_TIMEOUT;

impl App {
    /// Close it as closing its window does, and wait until it has ended;
    /// kill it if it hasn't within a few seconds.
    pub async fn quit(&self) -> Result<()> {
        if !self.is_open() {
            return Ok(());
        }
        let asked = self.ask(json!({"cmd": "quit"})).await;
        let ended = self.ended_within(QUITS_WITHIN).await;
        match (asked, ended) {
            (Ok(_), Some(status)) if status.success() => Ok(()),
            (Ok(_), Some(status)) => bail!("{}'s app exited with {status}; it said:\n{}", self.person, self.log_tail()),
            (Err(e), _) => {
                self.kill();
                Err(e.context("closing the app's window"))
            }
            (Ok(_), None) => {
                self.kill();
                bail!("{}'s app didn't end within {} s of closing its window", self.person, QUITS_WITHIN.as_secs())
            }
        }
    }

    /// Wait up to `d` for the app to end: how it ended, reaped and let go
    /// by the watchdog; `None` if it is still running.
    async fn ended_within(&self, d: Duration) -> Option<std::process::ExitStatus> {
        let started = Instant::now();
        loop {
            {
                let mut child = self.child.lock().unwrap();
                let pid = child.as_ref()?.id();
                if has_exited(pid) {
                    return child.take().map(|c| self.reap(c));
                }
            }
            if started.elapsed() >= d {
                return None;
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// Kill its process group now, and once it has ended let the watchdog
    /// forget it and reap it.
    pub fn kill(&self) {
        let child = self.child.lock().unwrap().take();
        if let Some(c) = child {
            signal_group(c.id(), libc::SIGKILL);
            wait_exited(c.id());
            self.reap(c);
        }
    }

    /// `c` has ended, unreaped (so its pid and group id are still ours):
    /// kill whatever it left in its group, tell the watchdog the group is
    /// gone, then reap it (the watchdog's rule: `-<pgid>` before reaping).
    fn reap(&self, mut c: Child) -> std::process::ExitStatus {
        let pid = c.id();
        signal_group(pid, libc::SIGKILL);
        self.tracker.release(pid);
        c.wait().unwrap_or_else(|_| std::os::unix::process::ExitStatusExt::from_raw(0))
    }

    /// The run is over: close it if it is still open.
    pub async fn close(&self) {
        if self.is_open() && self.quit().await.is_err() {
            self.kill();
        }
        self.kill();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.kill();
    }
}
