//! The steps an SSH run is shown as, and how each is doing.

use crate::language::Message;

/// The steps an SSH install is shown as, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RunStep {
    /// Reaching it by ssh (ssh may ask its questions in the terminal).
    Reach,
    /// Looking at what it is.
    Look,
    /// The plan and "Go on?".
    GoAhead,
    /// Copying Yori there (Updating).
    Copy,
    /// Starting it (Restarting).
    Start,
    /// It trusts this machine as its owner.
    Trust,
    /// Recording it here and dialing it.
    Connect,
}

impl RunStep {
    pub(super) const ALL: [RunStep; 7] = [
        RunStep::Reach,
        RunStep::Look,
        RunStep::GoAhead,
        RunStep::Copy,
        RunStep::Start,
        RunStep::Trust,
        RunStep::Connect,
    ];

    /// Its id in `state`.
    pub fn id(self) -> &'static str {
        match self {
            RunStep::Reach => "reach",
            RunStep::Look => "look",
            RunStep::GoAhead => "go-ahead",
            RunStep::Copy => "copy",
            RunStep::Start => "start",
            RunStep::Trust => "trust",
            RunStep::Connect => "connect",
        }
    }

    /// The step after it, if any.
    pub(super) fn next(self) -> Option<RunStep> {
        RunStep::ALL.iter().copied().find(|s| *s > self)
    }

    /// The step `yori connect`'s `step` event names.
    pub(super) fn of(step: &str) -> Option<RunStep> {
        match step {
            "copy" => Some(RunStep::Copy),
            "start" | "restart" => Some(RunStep::Start),
            "trust" => Some(RunStep::Trust),
            "record" | "dial" => Some(RunStep::Connect),
            _ => None,
        }
    }
}

/// How a step of a run is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    /// Not yet.
    Pending,
    /// Under way: our spinner.
    Current,
    /// Done: ticked.
    Done,
    /// It failed here: red.
    Failed,
}

impl StepState {
    /// Its id in `state`.
    pub fn id(self) -> &'static str {
        match self {
            StepState::Pending => "pending",
            StepState::Current => "current",
            StepState::Done => "done",
            StepState::Failed => "failed",
        }
    }
}

/// One step as the card shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownStep {
    /// Which.
    pub step: RunStep,
    /// As drawn ("Reaching build", "Updating").
    pub label: Message,
    /// Under it, dim (Looking's summary), if anything.
    pub detail: Option<String>,
    /// How it's doing.
    pub state: StepState,
}
