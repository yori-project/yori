//! Where a pane's terminal is, as the pane bar says it.

use crate::language::messages::panes;
use crate::language::{Said, Theirs};
/// Where a pane's terminal is, as the pane bar says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Its terminal is being started.
    Starting,
    /// Attaching to its terminal.
    Attaching,
    /// Showing its terminal live.
    Live,
    /// The daemon went away (it is restarting): the client reconnects by itself.
    Reconnecting,
    /// Its holder isn't answering: last screen kept, keys do nothing.
    Unreachable,
    /// Its program ended, with its code (or `None`, a signal or unknown).
    Exited(Option<u32>),
    /// Its holder died: how its program ended is unknown.
    Lost,
    /// Its holder died while it was kept: it comes back when the
    /// daemon next starts, as the list says.
    LostKept,
    /// Its attachment was closed (its session was left, or taken from what
    /// this connection may see), and why, if the daemon said; the terminal
    /// keeps running.
    Detached(Option<Said>),
    /// Its terminal no longer existed when Yori opened again.
    EndedWhileClosed,
    /// Starting or attaching failed, and why.
    Failed(Said),
    /// The app couldn't confirm a fork. Its terminal may be running.
    ForkUnknown,
    /// Its machine hasn't answered since launch (shown from the launch
    /// cache) or isn't answering: it attaches once it does.
    /// What its pane bar says meanwhile.
    Waiting(Said),
}

impl Status {
    /// As `state` says it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Starting => "starting",
            Status::Attaching => "attaching",
            Status::Live => "running",
            Status::Reconnecting => "reconnecting",
            Status::Unreachable => "unreachable",
            Status::Failed(_) => "failed",
            Status::Waiting(_) => "waiting",
            // Every remaining state persists across a change of connection.
            _ => self.persistent_state().expect("a persistent pane state"),
        }
    }

    /// States whose notes take precedence over a machine going offline.
    pub(super) fn persistent_state(&self) -> Option<&'static str> {
        match self {
            Status::Exited(_) => Some("exited"),
            Status::Lost => Some("lost"),
            Status::LostKept => Some("lost (kept)"),
            Status::Detached(_) => Some("detached"),
            Status::EndedWhileClosed => Some("ended"),
            Status::ForkUnknown => Some("fork outcome unknown"),
            Status::Starting
            | Status::Attaching
            | Status::Live
            | Status::Reconnecting
            | Status::Unreachable
            | Status::Failed(_)
            | Status::Waiting(_) => None,
        }
    }

    /// What the pane bar says, when it says more than the title.
    pub fn note(&self) -> Option<Said> {
        match self {
            Status::Starting | Status::Attaching | Status::Live => None,
            Status::Failed(why) | Status::Waiting(why) => Some(why.clone()),
            Status::Reconnecting => Some(panes::reconnecting().into()),
            Status::Unreachable => Some(panes::unreachable().into()),
            _ => self.persistent_note(),
        }
    }

    fn persistent_note(&self) -> Option<Said> {
        let said = match self {
            Status::Exited(Some(code)) => panes::exited_with(Theirs::number(code)),
            Status::Exited(None) => panes::exited(),
            Status::Lost => panes::lost(),
            Status::LostKept => panes::comes_back(),
            Status::Detached(None) => panes::detached(),
            Status::Detached(Some(why)) => panes::detached_because(why.clone()),
            Status::EndedWhileClosed => panes::ended_while_closed(),
            Status::ForkUnknown => panes::fork_unknown(),
            _ => return None,
        };
        Some(said.into())
    }

    /// Whether keys typed here may reach the program.
    pub fn takes_keys(&self) -> bool {
        matches!(self, Status::Live)
    }
}
