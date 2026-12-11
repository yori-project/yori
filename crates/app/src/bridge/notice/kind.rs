//! Which notice is which: its area, for the window's handlers, and its
//! kind in a few words, for what `perf.frame_causes` says asked for a frame
//! (client.md, Idle).

use super::Notice;

/// The part of the app a notice is about: the window handles each area's
/// notices together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    /// This machine's daemon: connecting, its sessions, its releases and
    /// relay, the forwards it holds, and what the app couldn't open; a
    /// pane's queue.
    ThisMachine,
    /// What the machines this home dials are like now: their list, reach,
    /// builds, sessions and pins.
    Machines,
    /// An answer to a change asked of a machine: a name, an SSH address,
    /// an update, its relay, forgetting it, a look at its programs or git.
    MachineAnswers,
    /// An answer to a change asked of a session: a terminal ended or kept,
    /// an arrangement, a move to a private session, the pins edited.
    SessionAnswers,
    /// A pane or a viewer: a terminal started or attached, what its
    /// attachment heard, a folder listed, a file or git or a shell read.
    Panes,
    /// A dialog's or a tab's own news: Add a machine, Share, history, chat,
    /// worktrees.
    Dialogs,
}

impl Notice {
    /// Which area this notice is about.
    pub fn area(&self) -> Area {
        match self {
            Notice::Connected { .. }
            | Notice::Unavailable(_)
            | Notice::Sessions(_)
            | Notice::LatestRelease(_)
            | Notice::ThisRelay(_)
            | Notice::DirectPaths(_)
            | Notice::Forwards(_)
            | Notice::NotOpened(_)
            | Notice::Queue { .. } => Area::ThisMachine,
            Notice::Machines(_)
            | Notice::Reach { .. }
            | Notice::MachineConnected { .. }
            | Notice::Build { .. }
            | Notice::FilesNotRead { .. }
            | Notice::MachineSessions { .. }
            | Notice::Pins { .. } => Area::Machines,
            Notice::Named { .. }
            | Notice::SshSet { .. }
            | Notice::Updated { .. }
            | Notice::RelaySet { .. }
            | Notice::NotForgotten { .. }
            | Notice::Looked { .. }
            | Notice::GitChecked { .. } => Area::MachineAnswers,
            Notice::Ended(_)
            | Notice::Kept(..)
            | Notice::Arranged { .. }
            | Notice::MovedPrivate { .. }
            | Notice::PinsEdited { .. } => Area::SessionAnswers,
            Notice::Started { .. }
            | Notice::AttachFailed { .. }
            | Notice::Pane { .. }
            | Notice::Listed { .. }
            | Notice::Read { .. }
            | Notice::Git { .. }
            | Notice::GitRead { .. }
            | Notice::ShellRead { .. } => Area::Panes,
            Notice::Connect(_) | Notice::Share(_) | Notice::History(_) | Notice::Chat(_) | Notice::Worktrees(_) => {
                Area::Dialogs
            }
        }
    }

    /// Which notice this is, in a few words: what `perf.frame_causes`
    /// says asked for a frame (client.md, Idle).
    pub fn kind(&self) -> &'static str {
        match self.area() {
            Area::ThisMachine => self.this_machine_kind(),
            Area::Machines => self.machines_kind(),
            Area::MachineAnswers => self.machine_answer_kind(),
            Area::SessionAnswers => self.session_answer_kind(),
            Area::Panes => self.pane_kind(),
            Area::Dialogs => self.dialog_kind(),
        }
    }

    fn this_machine_kind(&self) -> &'static str {
        match self {
            Notice::Connected { .. } => "notice: connected",
            Notice::Unavailable(_) => "notice: the daemon unavailable",
            Notice::Sessions(_) => "notice: this machine's sessions",
            Notice::LatestRelease(_) => "notice: the latest release",
            Notice::ThisRelay(_) => "notice: this machine's relay",
            Notice::DirectPaths(_) => "notice: whether this machine goes direct",
            Notice::Forwards(_) => "notice: forwards",
            Notice::NotOpened(_) => "notice: something not opened",
            Notice::Queue { .. } => "notice: a pane's queue",
            _ => unreachable!("only this machine's notices reach `this_machine_kind`"),
        }
    }

    fn machines_kind(&self) -> &'static str {
        match self {
            Notice::Machines(_) => "notice: the machines",
            Notice::Reach { .. } => "notice: a machine's reach",
            Notice::MachineConnected { .. } => "notice: a machine connected",
            Notice::Build { .. } => "notice: a machine's build",
            Notice::FilesNotRead { .. } => "notice: the files a machine's daemon didn't read",
            Notice::MachineSessions { .. } => "notice: a machine's sessions",
            Notice::Pins { .. } => "notice: a machine's pins",
            _ => unreachable!("only the machines' notices reach `machines_kind`"),
        }
    }

    fn machine_answer_kind(&self) -> &'static str {
        match self {
            Notice::Named { .. } => "notice: a machine named",
            Notice::SshSet { .. } => "notice: a machine's ssh address",
            Notice::Updated { .. } => "notice: a machine updated",
            Notice::RelaySet { .. } => "notice: a machine's relay turned",
            Notice::NotForgotten { .. } => "notice: a machine not forgotten",
            Notice::Looked { .. } => "notice: a look at a machine's programs",
            Notice::GitChecked { .. } => "notice: whether a machine has git",
            _ => unreachable!("only answers about a machine reach `machine_answer_kind`"),
        }
    }

    fn session_answer_kind(&self) -> &'static str {
        match self {
            Notice::Ended(_) => "notice: a terminal ended",
            Notice::Kept(..) => "notice: a machine kept",
            Notice::Arranged { .. } => "notice: an arrangement's answer",
            Notice::MovedPrivate { .. } => "notice: a move to a private session's answer",
            Notice::PinsEdited { .. } => "notice: the pins edited",
            _ => unreachable!("only answers about a session reach `session_answer_kind`"),
        }
    }

    fn pane_kind(&self) -> &'static str {
        match self {
            Notice::Pane { event, .. } => event_kind(event),
            Notice::Started { .. } => "notice: a terminal started",
            Notice::AttachFailed { .. } => "notice: an attach failed",
            Notice::Listed { .. } => "notice: a folder listed",
            Notice::Read { .. } => "notice: a file read",
            Notice::Git { .. } => "notice: a git job's answer",
            Notice::GitRead { .. } => "notice: a git read's answer",
            Notice::ShellRead { .. } => "notice: a shell log read",
            _ => unreachable!("only a pane's notices reach `pane_kind`"),
        }
    }

    fn dialog_kind(&self) -> &'static str {
        match self {
            Notice::Connect(_) => "notice: the add-a-machine card",
            Notice::Share(_) => "notice: sharing",
            Notice::History(_) => "notice: history",
            Notice::Chat(_) => "notice: chat",
            Notice::Worktrees(_) => "notice: worktrees",
            _ => unreachable!("only a dialog's notices reach `dialog_kind`"),
        }
    }
}

/// What a pane's attachment heard, in a few words.
fn event_kind(event: &yori_client::Event) -> &'static str {
    use yori_client::Event;
    match event {
        Event::Redraw(_) => "pane: its screen sent again",
        Event::History(_) => "pane: history",
        Event::Output(_) => "pane: output",
        Event::Size { .. } => "pane: its size",
        Event::Driver(_) | Event::Lead(_) => "pane: who drives",
        Event::Watchers(_) | Event::Looking(_) => "pane: who watches",
        _ => "pane: another event",
    }
}
