//! What an app leaves behind: the shot and state a failed run keeps, its log,
//! and the files of its own that hold a secret.

use super::{App, indent};
use anyhow::Result;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Duration;
use yori_scenario::AppRecord;

/// How long keeping a failed run's shot, and its state, may take each.
const EVIDENCE_WITHIN: Duration = Duration::from_secs(10);

impl App {
    /// The run failed: keep a shot of the window and its last state for
    /// the report, while it is still open.
    /// At most [`EVIDENCE_WITHIN`] for each of the two.
    pub async fn keep_evidence(&self) {
        let shot = self.dir.join("shot.png");
        let asked = self.is_open().then(|| self.ask(json!({"cmd": "shot", "path": shot})));
        if let Some(asked) = asked
            && matches!(tokio::time::timeout(EVIDENCE_WITHIN, asked).await, Ok(Ok(_)))
            && shot.is_file()
        {
            self.kept.lock().unwrap().shot = Some(shot);
        }
        let now = match self.is_open() {
            true => tokio::time::timeout(EVIDENCE_WITHIN, self.state()).await.ok().and_then(Result::ok),
            false => None,
        };
        let last = now.or_else(|| self.last.lock().unwrap().clone());
        if let Some(s) = last {
            let path = self.dir.join("state.json");
            if std::fs::write(&path, serde_json::to_string_pretty(&s).unwrap_or_default()).is_ok() {
                self.kept.lock().unwrap().state = Some(path);
            }
        }
    }

    /// What it left for the report.
    pub fn record(&self) -> AppRecord {
        let mut r = self.kept.lock().unwrap().clone();
        r.log = Some(self.log()).filter(|p| p.is_file());
        r
    }

    pub(super) fn log(&self) -> PathBuf {
        self.dir.join("app.log")
    }

    /// Every file of its own that holds `secret`: its log, and whatever it
    /// wrote in its homes (`window-state.json`, its settings, caches and state).
    /// Sockets and other files that aren't regular are passed over; so is its
    /// stand-in `yori`, which the harness wrote.
    pub fn files_holding(&self, secret: &str) -> Vec<PathBuf> {
        fn walk(dir: &Path, secret: &[u8], found: &mut Vec<PathBuf>, depth: usize) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for e in entries.flatten() {
                let Ok(kind) = e.file_type() else { continue };
                let path = e.path();
                if kind.is_dir() && depth < 8 {
                    walk(&path, secret, found, depth + 1);
                } else if kind.is_file()
                    && let Ok(bytes) = std::fs::read(&path)
                    && bytes.windows(secret.len()).any(|w| w == secret)
                {
                    found.push(path);
                }
            }
        }
        let mut found = Vec::new();
        if secret.is_empty() {
            return found;
        }
        walk(&self.dir, secret.as_bytes(), &mut found, 0);
        found.retain(|p| *p != self.dir.join("yori"));
        found
    }

    /// The last 30 lines it printed.
    pub(super) fn log_tail(&self) -> String {
        let log = std::fs::read_to_string(self.log()).unwrap_or_default();
        let lines: Vec<&str> = log.lines().collect();
        let tail = &lines[lines.len().saturating_sub(30)..];
        if tail.is_empty() { "  (nothing)".into() } else { indent(&tail.join("\n")) }
    }
}
