//! What the thread tells the window: each `Notice`, and which kind it is
//! for the window's turns. Its own module as the one language the client
//! thread speaks to the window in.

use crate::language::Said;
use crate::model::layout::PaneId;
use crate::model::machines::{MachineId, Reach};
use std::sync::Arc;
use tokio::sync::mpsc;
use yori_client::{Event, Machine, Pins, Session, Started};

mod kind;

pub use kind::NoticeGroup;

/// What the daemon said, for the model.
#[derive(Debug)]
pub enum Notice {
    /// A live request sent to owner devices.
    OpenAsked(MachineId, yori_client::OpenAsked),
    /// A checked handover's answer, bound to its original window and draft.
    Handover(crate::model::handover::protocol::Answer),
    /// Connected to this machine's daemon (or opened an in-process
    /// daemonless home when `daemonless` is true).
    Connected {
        /// This machine's id and name, as its daemon or home says (`None` if
        /// it didn't: it then stays "local").
        this: Option<(MachineId, String)>,
        /// True when running without a local daemon (remote-only mode).
        daemonless: bool,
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
        result: Result<(), Said>,
    },
    /// A machine's home relay as its own daemon told this app directly.
    HomeRelay {
        /// The machine (this machine or an owned remote machine).
        machine: MachineId,
        /// Its home relay, or why it has none.
        relay: Option<Result<yori_client::HomeRelay, yori_client::NoRelay>>,
    },
    /// How changing a machine's `network.relay` setting went.
    HomeRelaySet {
        /// The machine.
        machine: MachineId,
        /// Custom relay or `"off"`, or `None` for reset to default.
        relay: Option<String>,
        /// Done, or why not, in the daemon's words.
        result: Result<(), Said>,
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
        result: Result<String, Said>,
    },
    /// How a move to a private session asked of a machine ended: the new
    /// session, or the daemon's refusal.
    MovedPrivate {
        /// Which ask.
        op: u64,
        /// The new session, or why not.
        result: Result<yori_client::SessionId, Said>,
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
        why: Said,
    },
    /// A machine was renamed here, or why not.
    Named {
        /// The machine.
        machine: MachineId,
        /// The name it was asked to have.
        name: String,
        /// Done, or refused in the daemon's words.
        result: Result<(), Said>,
    },
    /// An edit to a session's structure was answered: always after the
    /// session list of its machine that shows it, so the window never
    /// undraws an edit the daemon made.
    Arranged {
        /// Which edit (`Effect::Arrange`'s `op`).
        op: u64,
        /// Done, or refused and why.
        result: Result<(), Said>,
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
        result: Result<crate::model::workspace::Read, Said>,
    },
    /// A viewer's file was written to its machine's daemon, or failed.
    Written {
        /// The viewer's pane.
        pane: PaneId,
        /// Edit generation snapshot saved.
        generation: u64,
        /// What it gave.
        result: Result<crate::model::workspace::WrittenFile, crate::model::workspace::WriteError>,
    },
    /// Work on a viewer's text was done (`Effect::ViewerWork`).
    ViewerWork(crate::model::workspace::files::ViewerWorkDone),
    /// An edit to a machine's pins was answered: always after the pins
    /// that show it.
    PinsEdited {
        /// Which edit (`Effect::EditPins`'s `op`).
        op: u64,
        /// Done, or refused and why.
        result: Result<(), Said>,
    },
    /// The terminal started for a pane, or why it didn't.
    Started {
        /// The pane.
        pane: PaneId,
        /// What happened.
        result: Result<Started, Said>,
    },
    /// The machine couldn't start a fork. Only its provisional tab goes.
    ForkRefused {
        /// The pane waiting for the new terminal.
        pane: PaneId,
        /// The refusal to show in its window.
        why: Said,
    },
    /// A fork may have started, but there is no confirmed destination.
    ForkUnknown {
        /// The provisional pane, never the source.
        pane: PaneId,
    },
    /// Attaching a pane failed.
    AttachFailed {
        /// The pane.
        pane: PaneId,
        /// Why.
        why: Said,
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
    /// Whether this listing's peer reports shared versus solo sessions.
    SessionPrivacyKnown {
        /// The machine whose listing follows.
        machine: MachineId,
        /// Whether sharing state is a known daemon fact.
        known: bool,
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
    Kept(bool, Result<(), Said>),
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
    /// The forwards this device's daemon holds, now, or what came of one
    /// asked for or stopped.
    Forwards(crate::model::forwards::ForwardsNotice),
    /// What a machine's daemon said about setting it up.
    Setup(crate::model::setup::SetupNotice),
    /// What git found for the changes view or the branch switcher.
    Git {
        /// The changes view it was for.
        pane: Option<PaneId>,
        /// The machine.
        machine: MachineId,
        /// What was asked.
        job: crate::model::changes::GitJob,
        /// What it found, or why it failed.
        result: Result<crate::model::changes::GitDone, Said>,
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
    NotOpened(Said),
    /// A machine's SSH address was set (or taken away), or why not.
    SshSet {
        /// The machine.
        machine: MachineId,
        /// What it was asked to have.
        ssh: Option<yori_client::SshAddress>,
        /// Done, or refused and why.
        result: Result<(), Said>,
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
        result: Result<yori_client::orchestrate::ScreenText, Said>,
    },
    /// What a machine's daemon says of it for a usage report.
    UsageFacts {
        /// The machine.
        machine: MachineId,
        /// Its usage ID and its system, each none where it has none to tell.
        facts: yori_client::UsageFacts,
    },
    /// An allowlisted App Bridge call forwarded by an owned daemon.
    AppBridgeAsk(MachineId, yori_client::AppAsk, tokio::sync::oneshot::Sender<yori_client::AppReply>),
    /// A browser agent control call (`cdp_open` / `cdp_http`) forwarded by an owned daemon.
    BrowserAsk {
        /// The machine whose daemon forwarded the call.
        machine: MachineId,
        /// Validated control call.
        ask: yori_client::BrowserAsk,
    },
    /// A streaming CDP WebSocket tunnel open request forwarded by an owned daemon.
    BrowserCdpOpen {
        /// The machine whose daemon forwarded the open request.
        machine: MachineId,
        /// Stream metadata.
        open: yori_client::BrowserCdpOpen,
    },
    /// A streaming CDP WebSocket tunnel was closed by the remote peer.
    BrowserCdpClosed {
        /// The machine whose daemon owns `cdp_id`.
        machine: MachineId,
        /// Closed tunnel id.
        cdp_id: u64,
    },
    /// Intercepted `Target.createTarget` from `chrome-devtools-mcp`: open a visible Agent pane.
    BrowserCdpNewPage(crate::model::browser::agent::NewPageRequest),
    /// Completed `tailremote status` or `tailremote start` probe on a remote machine.
    TailRemoteProbed {
        /// Target Remote Desktop pane.
        pane: PaneId,
        /// Generation of the probe that produced `status`.
        probe_gen: u64,
        /// Resulting TailRemote lifecycle status.
        status: crate::model::browser::tailremote::RemoteDesktopStatus,
    },
    /// Whether a machine's daemon advertises the `"mic"` capability.
    MicSupported(MachineId, bool),
    /// Result of starting a microphone stream on a pane.
    MicStarted(PaneId, Result<crate::model::mic::MicStartedInfo, Said>),
    /// Answer to a filesystem mutation, OS upload, or terminal file probe (M5w).
    FileOp(crate::model::workspace::files::FileOpNotice),
    /// Local sandbox VM lifecycle, configuration, and clone notices (M10j).
    Sandbox(crate::model::sandbox::SandboxNotice),
}
