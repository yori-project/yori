//! A session history entry's **Resume** button: offered on
//! each start of a terminal whose agent ran a conversation, while no
//! terminal of its machine runs that conversation, as the machine's
//! listing says (D27). Clicking it carries the conversation on, in the
//! folder the start recorded.

use crate::language::Said;
use std::path::PathBuf;
use yori_client::{Conversation, Happened};

/// What an entry's Resume button is, when it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resume {
    /// It resumes the agent `program`'s conversation when clicked.
    Ready {
        /// The agent's catalog id.
        program: String,
    },
    /// Busy: a Resume from its tab is starting, and until its machine
    /// answers no other is sent.
    Starting {
        /// The agent's catalog id.
        program: String,
    },
    /// Dimmed: the agent can't run there now, and `why` (its tooltip).
    Dimmed {
        /// The agent's catalog id.
        program: String,
        /// Why not: "yori-fake-agent isn't installed on studio".
        why: Said,
    },
}

impl Resume {
    /// The agent's catalog id.
    pub fn program(&self) -> &str {
        match self {
            Resume::Ready { program } | Resume::Starting { program } | Resume::Dimmed { program, .. } => program,
        }
    }

    /// It runs the agent when clicked.
    pub fn can_run(&self) -> bool {
        matches!(self, Resume::Ready { .. })
    }
}

/// The conversation and folder a terminal's start recorded, when it can
/// be resumed: both are there only for an agent started with one.
pub fn resumable(what: &Happened) -> Option<(&Conversation, &PathBuf)> {
    match what {
        Happened::TerminalStarted { conversation: Some(c), folder: Some(f), .. } => Some((c, f)),
        _ => None,
    }
}
