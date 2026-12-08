//! Where a pane's terminal is, as the pane bar says it.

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
    /// Its holder died while it was kept: it comes back as a shell when the
    /// daemon next starts, as the list says.
    LostKept,
    /// Its attachment was closed (its session was left, or taken from what
    /// this connection may see), and why, if the daemon said; the terminal
    /// keeps running.
    Detached(Option<String>),
    /// Its terminal no longer existed when Yori opened again.
    EndedWhileClosed,
    /// Starting or attaching failed, and why.
    Failed(String),
    /// Its machine hasn't answered since launch (shown from the launch
    /// cache) or isn't answering: it attaches once it does.
    /// What its pane bar says meanwhile.
    Waiting(String),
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
            Status::Exited(_) => "exited",
            Status::Lost => "lost",
            Status::LostKept => "lost (kept)",
            Status::Detached(_) => "detached",
            Status::EndedWhileClosed => "ended",
            Status::Failed(_) => "failed",
            Status::Waiting(_) => "waiting",
        }
    }

    /// What the pane bar says, when it says more than the title.
    pub fn note(&self) -> Option<String> {
        match self {
            Status::Starting | Status::Attaching | Status::Live => None,
            Status::Reconnecting => Some("reconnecting…".into()),
            Status::Unreachable => Some("unreachable".into()),
            Status::Exited(Some(code)) => Some(format!("exited with code {code}")),
            Status::Exited(None) => Some("exited".into()),
            Status::Lost => Some("lost".into()),
            Status::LostKept => Some("lost (kept): comes back as a shell when the daemon next starts".into()),
            Status::Detached(None) => Some("detached: its terminal keeps running".into()),
            Status::Detached(Some(why)) => Some(format!("detached: {why}")),
            Status::EndedWhileClosed => Some("ended while Yori was closed".into()),
            Status::Failed(why) | Status::Waiting(why) => Some(why.clone()),
        }
    }

    /// Whether keys typed here may reach the program.
    pub fn takes_keys(&self) -> bool {
        matches!(self, Status::Live)
    }
}
