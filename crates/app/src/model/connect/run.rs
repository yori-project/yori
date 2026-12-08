//! An SSH run followed in the card: where it has got from its events, and how it ended.

use super::super::layout::PaneId;
use super::plain_why::{capital, short_host};
use super::{RunStep, ShownStep, StepState};
use std::path::PathBuf;

/// A run's question (`question`'s `id`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// "Go on?" after the plan: Install / Cancel.
    GoOn,
    /// Lingering: Keep them running / Not now.
    Linger,
}

impl Asked {
    pub(super) fn parse(id: &str) -> Option<Asked> {
        match id {
            "go-on" => Some(Asked::GoOn),
            "linger" => Some(Asked::Linger),
            _ => None,
        }
    }

    /// Its id, as `yori connect` names it.
    pub fn id(self) -> &'static str {
        match self {
            Asked::GoOn => "go-on",
            Asked::Linger => "linger",
        }
    }

    /// Its command (`connect.go-on`, `connect.linger`).
    pub fn command(self) -> &'static str {
        match self {
            Asked::GoOn => "connect.go-on",
            Asked::Linger => "connect.linger",
        }
    }
}

/// How a run ended, from its events, or from its terminal when it said
/// nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEnd {
    /// Added: what it's called here, and the UDP warning if any.
    Done {
        /// Its name here.
        name: String,
        /// `installed`, `updated`, `same`.
        result: String,
        /// Its first round trip, if it answered.
        rtt_ms: Option<u64>,
        /// The warning, in the card's words.
        warning: Option<String>,
    },
    /// Failed: why (as it said), the card's one plain line, and what it
    /// took back.
    Failed {
        /// As `yori connect` said it.
        why: String,
        /// The card's line.
        said: String,
        /// What it took back, if it said.
        undone: Option<String>,
    },
}

/// The SSH install under way (or just ended), followed in the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// Which of this card's runs it is: what the bridge's answers name.
    pub id: u64,
    /// It was started with `--yes`: its questions answer
    /// themselves, the card shows none.
    pub auto: bool,
    /// What ssh asks it for now in its terminal (its prompt line, a
    /// password's or a passphrase's), if it does.
    pub asks: Option<String>,
    /// The terminal it runs in (its tab behind the card).
    pub pane: PaneId,
    /// Where it connects (`user@host`).
    pub dest: String,
    /// What it calls it, if the person said.
    pub name: Option<String>,
    /// Its events file, if it has one.
    pub file: Option<PathBuf>,
    /// The step it has got to.
    pub at: RunStep,
    /// `looked`'s summary.
    pub summary: Option<String>,
    /// The plan's kind (`install`, `update`, `same`).
    pub kind: Option<String>,
    /// The plan's numbered lines, and the line after them.
    pub plan: Vec<String>,
    /// The line after the plan.
    pub note: Option<String>,
    /// It has started again an old daemon (`restart`), not a fresh one.
    pub restart: bool,
    /// The question it asks now, and as it asks it.
    pub question: Option<(Asked, String)>,
    /// The person's answer to it was typed into the terminal; waiting
    /// for `yori connect` to take it.
    pub answering: Option<Asked>,
    /// How it ended.
    pub end: Option<RunEnd>,
    /// Its terminal ended (with how), or `None` while it runs.
    pub exited: Option<Installing>,
    /// Its events file is still being read, until the reader's last word.
    pub following: bool,
    /// The card was closed for its terminal to be answered ("Answer in a
    /// terminal"): it opens again when the run moves on.
    pub returning: bool,
    /// The machines were read again once it ended.
    pub refreshed: bool,
}
impl Run {
    /// The machine as the card names it until it's added: the name asked
    /// for, else the host of the destination (`deploy@build:22` is `build`).
    pub fn short(&self) -> String {
        if let Some(n) = &self.name {
            return n.clone();
        }
        short_host(&self.dest)
    }

    /// Whether it has ended (said so, or its terminal has).
    pub fn is_over(&self) -> bool {
        self.end.is_some()
    }

    /// Whether ssh may be asking in its terminal (before it has looked).
    pub fn reaching(&self) -> bool {
        self.end.is_none() && self.at <= RunStep::Reach
    }

    /// Its steps as the card shows them: Copying and Starting are
    /// left out when there's nothing to install (`same`).
    pub fn steps(&self) -> Vec<ShownStep> {
        let same = self.kind.as_deref() == Some("same");
        let shown: Vec<RunStep> =
            RunStep::ALL.into_iter().filter(|s| !(same && matches!(s, RunStep::Copy | RunStep::Start))).collect();
        let current = shown.iter().copied().find(|s| *s >= self.at);
        shown
            .into_iter()
            .map(|step| ShownStep {
                step,
                label: self.step_label(step),
                detail: match step {
                    RunStep::Look => self.summary.clone(),
                    _ => None,
                },
                state: self.step_state(step, current),
            })
            .collect()
    }

    /// How `step` is doing; `current` is the first step shown not yet passed.
    fn step_state(&self, step: RunStep, current: Option<RunStep>) -> StepState {
        match &self.end {
            Some(RunEnd::Done { .. }) => StepState::Done,
            _ if Some(step) == current => match self.end {
                Some(RunEnd::Failed { .. }) => StepState::Failed,
                _ => StepState::Current,
            },
            _ if step < self.at => StepState::Done,
            _ => StepState::Pending,
        }
    }

    /// What `step` is called: its own label, or the one this run's plan
    /// or `--yes` gives it instead.
    fn step_label(&self, step: RunStep) -> String {
        let update = self.kind.as_deref() == Some("update");
        let (label, instead) = match step {
            RunStep::Reach => return format!("Reaching {}", self.short()),
            RunStep::Look => ("Looking", None),
            // Add was the go-ahead: it only shows its plan.
            RunStep::GoAhead => ("Your go-ahead", self.auto.then_some("The plan")),
            RunStep::Copy => ("Copying Yori", update.then_some("Updating")),
            RunStep::Start => ("Starting it", (update || self.restart).then_some("Restarting")),
            RunStep::Trust => ("Trusting this machine", None),
            RunStep::Connect => ("Connecting", None),
        };
        instead.unwrap_or(label).into()
    }

    /// Its terminal ended, and every event it wrote has been read: what
    /// it didn't say is taken from how its terminal ended (a `yori
    /// connect` without `--events` says nothing).
    pub(super) fn settle(&mut self) {
        if self.end.is_some() {
            return;
        }
        let Some(exited) = &self.exited else { return };
        self.question = None;
        self.end = Some(match exited {
            Installing::Running | Installing::Done => {
                RunEnd::Done { name: self.short(), result: "installed".into(), rtt_ms: None, warning: None }
            }
            Installing::Failed(code, why) => {
                let why = match (code, why) {
                    (Some(code), _) => format!("yori connect ended with exit code {code}"),
                    (None, Some(why)) => format!("yori connect didn't finish: {why}"),
                    (None, None) => "yori connect didn't finish".into(),
                };
                RunEnd::Failed { said: format!("{}: Show details says why.", capital(&why)), why, undone: None }
            }
        });
    }
}
/// How the run's terminal is doing, from its pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installing {
    /// `yori connect` runs in its tab.
    Running,
    /// It ended well.
    Done,
    /// It ended otherwise, with its code if it had one, or didn't start.
    Failed(Option<u32>, Option<String>),
}
