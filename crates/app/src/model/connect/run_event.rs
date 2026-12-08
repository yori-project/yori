//! The events `yori connect --events <file>` writes, read line by line.

use super::MAX_EVENT_LINE;
use serde::Deserialize;

/// One line of `yori connect --events <file>`: fields the card doesn't use are ignored, and so is an event it
/// doesn't know.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum RunEvent {
    /// Before ssh is run.
    Reaching {
        /// The destination, as given.
        #[serde(default)]
        dest: String,
    },
    /// Once it has looked at the server.
    Looked {
        /// The line it prints ("Linux x86_64, home /home/alice; no yori there yet").
        #[serde(default)]
        summary: String,
    },
    /// The plan, before "Go on?".
    Plan {
        /// `install`, `update`, `same` (or `uninstall`).
        #[serde(default)]
        kind: String,
        /// Its numbered lines, as printed.
        #[serde(default)]
        items: Vec<String>,
        /// The line after them.
        #[serde(default)]
        note: Option<String>,
    },
    /// As it asks.
    Question {
        /// `go-on` or `linger`.
        #[serde(default)]
        id: String,
        /// As asked.
        #[serde(default)]
        text: String,
    },
    /// Once answered (in its terminal).
    Answer {
        /// Which question.
        #[serde(default)]
        id: String,
        /// The answer.
        #[serde(default)]
        yes: bool,
    },
    /// Around each step.
    Step {
        /// `copy`, `start`, `restart`, `trust`, `record`, `dial`.
        #[serde(default)]
        step: String,
        /// `begin` or `done`.
        #[serde(default)]
        state: String,
    },
    /// At the end, on success.
    Done {
        /// `installed`, `updated`, `same` (`removed`).
        #[serde(default)]
        result: String,
        /// What the machine is called here.
        #[serde(default)]
        name: Option<String>,
        /// The round trip of its first dial, if it answered.
        #[serde(default)]
        rtt_ms: Option<f64>,
        /// The UDP line, if its port isn't reachable from here.
        #[serde(default)]
        warning: Option<String>,
    },
    /// At the end, on failure or Ctrl-C.
    Failed {
        /// The error, in words.
        #[serde(default)]
        why: String,
        /// What it took back, in words.
        #[serde(default)]
        undone: Option<String>,
    },
    /// An event this card doesn't know.
    #[serde(other)]
    Other,
}

/// A run's events file read so far: the bytes after its last whole line.
#[derive(Debug, Default)]
pub struct EventLines {
    partial: Vec<u8>,
    /// The line under way is past [`MAX_EVENT_LINE`]: skipped to its end.
    skipping: bool,
}

impl EventLines {
    /// The events in `bytes`, the next of the file: each whole line that
    /// is one, in order; a line not yet ended is kept for the next read,
    /// and one that isn't an event (or is too long) is skipped.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<RunEvent> {
        let mut out = Vec::new();
        for &b in bytes {
            if b == b'\n' {
                if !std::mem::take(&mut self.skipping)
                    && let Ok(event) = serde_json::from_slice::<RunEvent>(&self.partial)
                {
                    out.push(event);
                }
                self.partial.clear();
            } else if !self.skipping {
                self.partial.push(b);
                if self.partial.len() > MAX_EVENT_LINE {
                    self.partial.clear();
                    self.skipping = true;
                }
            }
        }
        out
    }
}
