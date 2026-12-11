//! What the thread tells the window: each `Notice`, and which kind it is
//! for the window's turns. Its own module as the one language the client
//! thread speaks to the window in.

use crate::model::layout::PaneId;
use crate::model::machines::{MachineId, Reach};
use std::sync::Arc;
use tokio::sync::mpsc;
use yori_client::{Event, Machine, Pins, Session, Started};

/// What the daemon said, for the model.
#[derive(Debug)]
pub enum Notice {
    /// Connected to this machine's daemon.
    Connected {
        /// This machine's id and name, as its daemon says (`None` if it
        /// didn't: it then stays "local").
        this: Option<(MachineId, String)>,
    },
    /// The daemon can't be reached, and why.
    Unavailable(String),
    /// This machine's sessions, now.
    Sessions(Vec<Session>),
    /// The machines this home dials, now: read at connecting, and again
    /// whenever its daemon says they changed, when the
    /// window gains focus and after the app changes them.
    Machines(Vec<Machine>),
    /// How another machine is reached now.
    Reach {
        /// The machine.
        machine: MachineId,
        /// How.
        reach: Reach,
    },
    /// Another machine was reached.
    MachineConnected {
        /// The machine.
        machine: MachineId,
        /// Its latest round trip in microseconds, kept current without a
        /// notice (only a real change is told: `Notice::Reach`).
        rtt: Arc<std::sync::atomic::AtomicU64>,
    },
    /// What a machine's client is told of its daemon's build, as each
    /// connection's welcome says it: now and at each change, nothing asked.
    Build {
        /// The machine (this one by its id).
        machine: MachineId,
        /// Its release, the hash of its binary, and the commit it was built
        /// from and whether the release pipeline built it, when it says;
        /// `None` while not told.
        build: Option<yori_client::Build>,
    },
    /// What a machine's client is told of the files its daemon didn't
    /// read, now and at each change.
    FilesNotRead {
        /// The machine (this one by its id).
        machine: MachineId,
        /// The files left alone and set aside; `None` while not told.
        told: Option<yori_client::FilesNotRead>,
    },
    /// How turning a machine's relay on or off went.
    RelaySet {
        /// The machine.
        machine: MachineId,
        /// On, or off.
        on: bool,
        /// Done, or why not, in the home's or the machine's words.
        result: Result<(), String>,
    },
    /// The newest signed release this machine's daemon knows of, as it
    /// tells it: `None` while it knows of none.
    LatestRelease(Option<String>),
    /// This machine's home relay, as a person reads it, or why it has
    /// none, as its daemon told: `None` while it
    /// hasn't told.
    ThisRelay(Option<Result<String, yori_client::NoRelay>>),
    /// Whether this machine goes direct, as its daemon tells it, now and each
    /// time it changes.
    DirectPaths(yori_client::DirectPaths),
    /// How an update asked of a machine's daemon ended: the version it runs
    /// now, or why not.
    Updated {
        /// The machine.
        machine: MachineId,
        /// The version it installed, or why it didn't.
        result: Result<String, String>,
    },
    /// How a move to a private session asked of a machine ended: the new
    /// session, or the daemon's refusal.
    MovedPrivate {
        /// Which ask.
        op: u64,
        /// The new session, or why not.
        result: Result<yori_client::SessionId, String>,
    },
    /// Another machine's sessions, now.
    MachineSessions {
        /// The machine.
        machine: MachineId,
        /// Its sessions.
        sessions: Vec<Session>,
    },
    /// A machine's pins and groups, now (`None` for a member).
    Pins {
        /// The machine.
        machine: MachineId,
        /// Its pins.
        pins: Option<Pins>,
    },
    /// Forgetting a machine or leaving a session shared with you didn't
    /// work, and why.
    NotForgotten {
        /// The machine.
        machine: MachineId,
        /// Why.
        why: String,
    },
    /// A machine was renamed here, or why not.
    Named {
        /// The machine.
        machine: MachineId,
        /// The name it was asked to have.
        name: String,
        /// Done, or refused in the daemon's words.
        result: Result<(), String>,
    },
    /// An edit to a session's structure was answered: always after the
    /// session list of its machine that shows it, so the window never
    /// undraws an edit the daemon made.
    Arranged {
        /// Which edit (`Effect::Arrange`'s `op`).
        op: u64,
        /// Done, or refused and why.
        result: Result<(), String>,
    },
    /// This machine's client's connection to its daemon, now or changed.
    LocalConnection(yori_client::Connection),
    /// A folder's listing, or why not.
    Listed {
        /// The machine.
        machine: MachineId,
        /// The folder, as asked.
        path: String,
        /// Who asked, and takes it.
        asker: crate::model::files::Asker,
        /// Its entries, or why not.
        result: Result<yori_client::files::Listing, crate::model::files::Refusal>,
    },
    /// A viewer's file, read and made ready (its text decoded and
    /// highlighted here, off the window's thread), or why not.
    Read {
        /// The viewer's pane.
        pane: PaneId,
        /// What it gave.
        result: Result<crate::model::workspace::Read, String>,
    },
    /// An edit to a machine's pins was answered: always after the pins
    /// that show it.
    PinsEdited {
        /// Which edit (`Effect::EditPins`'s `op`).
        op: u64,
        /// Done, or refused and why.
        result: Result<(), String>,
    },
    /// The terminal started for a pane, or why it didn't.
    Started {
        /// The pane.
        pane: PaneId,
        /// What happened.
        result: Result<Started, String>,
    },
    /// Attaching a pane failed.
    AttachFailed {
        /// The pane.
        pane: PaneId,
        /// Why.
        why: String,
    },
    /// A pane's attachment heard something.
    Pane {
        /// The pane.
        pane: PaneId,
        /// What.
        event: Event,
    },
    /// Whether a machine's daemon says who ends terminals (and checks an
    /// end): told before its first list, and again when that changes.
    ChecksEnds {
        /// The machine.
        machine: MachineId,
        /// Whether it does.
        checks: bool,
    },
    /// A terminal taken off a machine's list, told before the list without it.
    Removed {
        /// The machine.
        machine: MachineId,
        /// Which, and who removed it and had ended it.
        removal: yori_client::Removal,
    },
    /// End `ending` was answered.
    EndChecked {
        /// Which end.
        ending: u64,
        /// How.
        outcome: crate::model::workspace::EndOutcome,
    },
    /// Keeping a terminal (`true`) or no longer keeping it finished, or
    /// why it didn't.
    Kept(bool, Result<(), String>),
    /// What Add a machine's card asked came back.
    Connect(crate::model::connect::ConnectNotice),
    /// What the Share dialog asked came back.
    Share(crate::model::share::ShareNotice),
    /// What a session history tab asked came back, or its machine's
    /// history news.
    History(crate::model::history::HistoryNotice),
    /// What a session's chat said.
    Chat(crate::model::chat::ChatNotice),
    /// What a worktrees tab or a machine's worktrees icon asked came back.
    Worktrees(crate::model::worktrees::WorktreesNotice),
    /// What git found for the changes view or the branch switcher.
    Git {
        /// The changes view it was for.
        pane: Option<PaneId>,
        /// The machine.
        machine: MachineId,
        /// What was asked.
        job: crate::model::changes::GitJob,
        /// What it found, or why it failed.
        result: Result<crate::model::changes::GitDone, String>,
    },
    /// A pane's own queue, which its attachment's notices come in from
    /// now on (taken by [`Bridge::notices`] itself, never handed on).
    Queue {
        /// The pane.
        pane: PaneId,
        /// Its queue.
        notices: mpsc::Receiver<Notice>,
    },
    /// Something the app ran on this machine couldn't start, and why.
    NotOpened(String),
    /// A machine's SSH address was set (or taken away), or why not.
    SshSet {
        /// The machine.
        machine: MachineId,
        /// What it was asked to have.
        ssh: Option<yori_client::SshAddress>,
        /// Done, or refused and why.
        result: Result<(), String>,
    },
    /// What a look at a machine found installed of the catalog's programs,
    /// or why it couldn't look.
    Looked {
        /// The machine.
        machine: MachineId,
        /// What it found.
        result: Result<crate::model::catalog::Installed, String>,
    },
    /// Whether a machine has git, or why it couldn't be checked.
    GitChecked {
        /// The machine.
        machine: MachineId,
        /// What the check said.
        result: Result<bool, String>,
    },
    /// What a read of git in a folder found, or why it failed.
    GitRead {
        /// The machine.
        machine: MachineId,
        /// The folder.
        folder: std::path::PathBuf,
        /// What it found.
        result: Result<yori_client::GitRead, String>,
    },
    /// Read-only screen snapshot for a helper shell in the side panel.
    ShellRead {
        /// The terminal's machine.
        machine: MachineId,
        /// The helper terminal id.
        terminal: yori_client::TerminalId,
        /// The read screen text, or why reading failed.
        result: Result<yori_client::orchestrate::ScreenText, String>,
    },
}

/// Which part of the window takes a notice in: [`Notice::group`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeGroup {
    /// The window itself: a pane's event, drawn in its own window, and the
    /// notices whose redraw it decides.
    Window,
    /// This machine's daemon, and what it says of the app's release, the
    /// relays and its paths.
    Daemon,
    /// The machines this home dials, as their daemons tell.
    Machine,
    /// Pins, folders and a viewer's file.
    Files,
    /// An answer to what the app asked of a terminal or the layout.
    Answer,
    /// A feature's own: a card, a panel, a tab.
    Feature,
}

/// [`Notice::kind`] and [`Notice::group`] from a row per notice
/// (`Variant { .. } => "kind", Group;`, or `(_)` / `(..)` for a tuple
/// one), so each notice's words and its taker are said once; a pane's
/// event, whose words are its event's, is the one not in a row. Both are
/// matches with no catch-all: a notice added without a row doesn't
/// compile.
macro_rules! notices {
    ($($variant:ident $fields:tt => $kind:literal, $group:ident;)*) => {
        impl Notice {
            /// Which notice this is, in a few words: what `perf.frame_causes`
            /// says asked for a frame (client.md, Idle).
            pub fn kind(&self) -> &'static str {
                match self {
                    $(Notice::$variant $fields => $kind,)*
                    Notice::Pane { event, .. } => pane_event_kind(event),
                }
            }

            /// Which part of the window takes it in.
            pub fn group(&self) -> NoticeGroup {
                match self {
                    $(Notice::$variant $fields => NoticeGroup::$group,)*
                    Notice::Pane { .. } => NoticeGroup::Window,
                }
            }
        }
    };
}

notices! {
    Connected { .. } => "notice: connected", Daemon;
    Unavailable(_) => "notice: the daemon unavailable", Daemon;
    Sessions(_) => "notice: this machine's sessions", Window;
    Machines(_) => "notice: the machines", Machine;
    Reach { .. } => "notice: a machine's reach", Window;
    MachineConnected { .. } => "notice: a machine connected", Machine;
    Build { .. } => "notice: a machine's build", Machine;
    FilesNotRead { .. } => "notice: the files a machine's daemon didn't read", Machine;
    Updated { .. } => "notice: a machine updated", Machine;
    LatestRelease(_) => "notice: the latest release", Daemon;
    ThisRelay(_) => "notice: this machine's relay", Daemon;
    RelaySet { .. } => "notice: a machine's relay turned", Daemon;
    DirectPaths(_) => "notice: whether this machine goes direct", Daemon;
    MachineSessions { .. } => "notice: a machine's sessions", Machine;
    Pins { .. } => "notice: a machine's pins", Files;
    NotForgotten { .. } => "notice: a machine not forgotten", Machine;
    Named { .. } => "notice: a machine named", Machine;
    Arranged { .. } => "notice: an arrangement's answer", Answer;
    MovedPrivate { .. } => "notice: a move to a private session's answer", Answer;
    Listed { .. } => "notice: a folder listed", Files;
    LocalConnection(_) => "notice: this machine's connection", Daemon;
    Read { .. } => "notice: a file read", Files;
    PinsEdited { .. } => "notice: the pins edited", Files;
    Started { .. } => "notice: a terminal started", Answer;
    AttachFailed { .. } => "notice: an attach failed", Answer;
    EndChecked { .. } => "notice: an end was answered", Answer;
    ChecksEnds { .. } => "notice: whether a machine checks ends", Machine;
    Removed { .. } => "notice: a terminal was removed", Machine;
    Kept(..) => "notice: a machine kept", Answer;
    Connect(_) => "notice: the add-a-machine card", Feature;
    Share(_) => "notice: sharing", Feature;
    History(_) => "notice: history", Feature;
    Chat(_) => "notice: chat", Feature;
    Worktrees(_) => "notice: worktrees", Feature;
    Git { .. } => "notice: a git job's answer", Feature;
    Queue { .. } => "notice: a pane's queue", Feature;
    NotOpened(_) => "notice: something not opened", Answer;
    SshSet { .. } => "notice: a machine's ssh address", Feature;
    Looked { .. } => "notice: a look at a machine's programs", Window;
    GitChecked { .. } => "notice: whether a machine has git", Feature;
    GitRead { .. } => "notice: a git read's answer", Window;
    ShellRead { .. } => "notice: a shell log read", Window;
}

/// Which pane event this is, in a few words, as [`Notice::kind`] says.
fn pane_event_kind(event: &yori_client::Event) -> &'static str {
    match event {
        yori_client::Event::Redraw(_) => "pane: its screen sent again",
        yori_client::Event::History(_) => "pane: history",
        yori_client::Event::Output(_) => "pane: output",
        yori_client::Event::Size { .. } => "pane: its size",
        yori_client::Event::Driver(_) | yori_client::Event::Lead(_) => "pane: who drives",
        yori_client::Event::Watchers(_) | yori_client::Event::Looking(_) => "pane: who watches",
        _ => "pane: another event",
    }
}
