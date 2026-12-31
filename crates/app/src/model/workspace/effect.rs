//! What the model wants the client crate to do: every rule in the workspace
//! queues an [`Effect`], and the app takes them each turn and hands them on. It
//! is the one type every part of the workspace and the app share, so it stands
//! alone.

use super::super::connect::ConnectEffect;
use super::super::layout::PaneId;
use super::super::machines::MachineId;
use super::system_open::SystemOpen;
use std::path::PathBuf;
use yori_client::{Arrange, SessionId, Size, StartTerminal, TerminalId};

/// What the model wants the client crate to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// One explicit checked handover operation; brief diagnostics are redacted.
    Handover(crate::model::handover::protocol::Call),
    /// Start a terminal for `pane` on `machine`; the answer comes to
    /// [`Workspace::on_started`].
    Start {
        /// The machine it starts on.
        machine: MachineId,
        /// The pane it is for.
        pane: PaneId,
        /// What to start.
        what: StartTerminal,
    },
    /// Start a private tab from the source terminal's saved conversation.
    ForkConversation(super::tabs::ForkRequest),
    /// Attach `pane` to `terminal` on `machine` with a window of `size`.
    Attach {
        /// The terminal's machine.
        machine: MachineId,
        /// The pane.
        pane: PaneId,
        /// Its terminal.
        terminal: TerminalId,
        /// The terminal's session, when known: an attach waits for a
        /// `Leave` of it sent before.
        session: Option<SessionId>,
        /// The pane's size in cells.
        size: Size,
    },
    /// Leave `pane`'s terminal; it keeps running.
    Detach {
        /// The pane.
        pane: PaneId,
    },
    /// Keys for `pane`'s program.
    Input {
        /// The pane.
        pane: PaneId,
        /// The bytes, as a terminal sends them.
        bytes: Vec<u8>,
    },
    /// The size of `pane`, which drives.
    Resize {
        /// The pane.
        pane: PaneId,
        /// Its size in cells.
        size: Size,
    },
    /// Take control of `pane`'s terminal.
    Take {
        /// The pane.
        pane: PaneId,
    },
    /// Hand control of `pane`'s terminal back: nobody drives it then.
    HandBack {
        /// The pane.
        pane: PaneId,
    },
    /// Hand control of `pane`'s terminal to `to`.
    Give {
        /// The pane.
        pane: PaneId,
        /// Who drives it next.
        to: yori_client::MemberId,
    },
    /// Ask to drive `pane`'s terminal, never taking it (`drive.ask`).
    Ask {
        /// The pane.
        pane: PaneId,
    },
    /// Take back this pane's ask to drive.
    CancelAsk {
        /// The pane.
        pane: PaneId,
    },
    /// Turn `by`'s ask down: "Not now".
    NotNow {
        /// The pane.
        pane: PaneId,
        /// Who asked.
        by: yori_client::MemberId,
    },
    /// Tell `pane`'s daemon this window's person has seen its terminal's
    /// agent up to `turn`: its tab was viewed.
    Seen {
        /// The pane.
        pane: PaneId,
        /// The turns ended when it was viewed.
        turn: u64,
    },
    /// Say whether this window's person looks at `pane`'s terminal now: its
    /// attachment says so once it has stayed.
    LookingAt {
        /// The pane.
        pane: PaneId,
        /// They look at it now.
        looking: bool,
    },
    /// End a terminal's program only if nobody but this person and
    /// `others` is on it (asked first when someone is), checked by its
    /// daemon; the answer comes to [`Workspace::on_end_checked`].
    EndChecked {
        /// Which end, for its answer.
        ending: u64,
        /// Its machine.
        machine: MachineId,
        /// The terminal.
        terminal: TerminalId,
        /// Who the person was asked about: they may be on it.
        others: Vec<super::end_question::onlooker::Onlooker>,
    },
    /// Keep a terminal, or no longer keep it; the answer
    /// comes to [`Workspace::on_kept`].
    KeepTerminal {
        /// Its machine.
        machine: MachineId,
        /// The terminal.
        terminal: TerminalId,
        /// Kept, or not.
        keep: bool,
    },
    /// Ask `machine` to move `terminal` to a private session of this
    /// person's; the answer comes to
    /// [`Workspace::on_moved_private`].
    MovePrivate {
        /// Its machine.
        machine: MachineId,
        /// The terminal.
        terminal: TerminalId,
        /// Which ask, for its answer.
        op: u64,
    },
    /// Remove an exited terminal from the list.
    Remove {
        /// Its machine.
        machine: MachineId,
        /// The terminal.
        terminal: TerminalId,
    },
    /// Leave a session no pane shows any more, so the daemon no longer
    /// lists this app among its members.
    Leave {
        /// Its machine.
        machine: MachineId,
        /// The session.
        session: SessionId,
    },
    /// The window gained focus: reach the daemon again if it
    /// couldn't be reached, and read again which machines this home dials
    /// (its daemon says when they change: this is only for
    /// one that didn't). The session lists are always current.
    Refresh,
    /// Ask `machine`'s daemon to update it to `version` (the latest with
    /// none), and say how it went.
    UpdateMachine {
        /// The machine.
        machine: MachineId,
        /// The release.
        version: Option<String>,
    },
    /// Dial these kept machines again, which refused this home's key
    /// (the window gained focus: they may trust it now).
    Redial {
        /// The machines.
        machines: Vec<MachineId>,
    },
    /// Keep a client of exactly these other machines: one
    /// not kept before is dialed (at most 8 at once), one no longer kept
    /// is let go. Said whenever the set changes.
    Keep {
        /// The machines, by id (their fingerprints: what each is dialed by).
        machines: Vec<MachineId>,
    },
    /// Dial `machine` no more (`yori machines rm`), after leaving the
    /// sessions `leave` names there (for good) if any: "Remove…" on a
    /// machine that no longer trusts this one, "Leave" on a shared session, and
    /// a Machines card's "Remove…" or "Leave…".
    Forget {
        /// The machine.
        machine: MachineId,
        /// The sessions to leave first.
        leave: Vec<SessionId>,
        /// Forget the machine (else only leave the session).
        forget: bool,
    },
    /// `pane` fed this many bytes of redraw and output to its screen:
    /// credit for more.
    Fed {
        /// The pane.
        pane: PaneId,
        /// How many bytes.
        bytes: usize,
    },
    /// What Add a machine's card asks of the client crate: its answers come to
    /// [`Workspace::on_connect`].
    Connect(ConnectEffect),
    /// What the Share dialog asks of a machine's client:
    /// its answers come to [`Workspace::on_share`].
    Share(super::super::share::ShareEffect),
    /// What a session's history tab asks of its machine's client: its answers
    /// come to [`Workspace::on_history`].
    History(super::super::history::HistoryEffect),
    /// What a session's chat is asked.
    Chat(super::super::chat::ChatEffect),
    /// What a worktrees tab or a machine's worktrees icon asks of that
    /// machine's client: its answers come to
    /// [`Workspace::on_worktrees`].
    Worktrees(super::super::worktrees::WorktreesEffect),
    /// What a port chip, a link, a machine's card or a command asks of
    /// this device's daemon about forwards: its answers come to
    /// [`Workspace::on_forwards`].
    Forwards(super::super::forwards::ForwardsEffect),
    /// Ask a machine's daemon about setting it up.
    Setup(super::super::setup::SetupEffect),
    /// What an embedded Browser pane asks of the device-local browser host.
    Browser(super::super::browser::state::BrowserEffect),
    /// What the window has the system open itself.
    SystemOpen(SystemOpen),
    /// Git on `machine` for the changes view or the branch switcher: its answer
    /// comes to [`Workspace::on_git_done`].
    Git {
        /// The changes view it's for, if one is.
        pane: Option<PaneId>,
        /// The machine.
        machine: MachineId,
        /// What.
        job: super::super::changes::GitJob,
    },
    /// One edit to a session's structure, already
    /// drawn: its answer comes to [`Workspace::on_arranged`], after the
    /// session list that shows it.
    Arrange {
        /// The machine.
        machine: MachineId,
        /// The session there.
        session: SessionId,
        /// Which of this app's edits it is.
        op: u64,
        /// The edit.
        edit: Arrange,
    },
    /// List a folder of `machine`: its answer comes
    /// to [`Workspace::on_listed`]. At most 4 per machine are in flight
    /// (the files model holds the rest).
    ListFolder {
        /// The machine.
        machine: MachineId,
        /// The folder: from its home ("" for home itself), or absolute.
        path: String,
        /// Who asked, and takes the answer.
        asker: crate::model::files::Asker,
    },
    /// Read a viewer's file: its answer comes to
    /// [`Workspace::on_read`], its text made ready off the window's thread.
    ReadFile {
        /// The machine.
        machine: MachineId,
        /// The viewer's pane.
        pane: PaneId,
        /// The file: from its machine's home, or absolute.
        path: String,
        /// The stamp of what the viewer shows: a file still so isn't
        /// made ready again.
        known: Option<yori_client::files::Stamp>,
    },
    /// Write a viewer's edited bytes atomically to its machine's daemon:
    /// its answer comes to [`Workspace::on_written`].
    WriteFile {
        /// The machine.
        machine: MachineId,
        /// The viewer's pane.
        pane: PaneId,
        /// The file: from its machine's home, or absolute.
        path: String,
        /// Exact bytes to write.
        bytes: Vec<u8>,
        /// Reject if the file changed since this stamp (`None` to overwrite).
        unchanged: Option<yori_client::files::Stamp>,
        /// Editor generation snapshot being saved.
        generation: u64,
    },
    /// Work on a viewer's text off the window's thread: its answer comes to
    /// [`Workspace::on_viewer_work`].
    ViewerWork(super::files::ViewerWork),
    /// One edit to a machine's pins, already drawn: its answer comes
    /// to [`Workspace::on_pins_edited`], after the pins that show it.
    EditPins {
        /// The machine.
        machine: MachineId,
        /// Which of this app's pin edits it is.
        op: u64,
        /// The edit.
        edit: yori_client::PinEdit,
    },
    /// Check whether `machine` has git: the answer comes
    /// to [`Workspace::on_git_checked`].
    GitCheck {
        /// The machine.
        machine: MachineId,
    },
    /// Read git in `folder` on `machine`: the answer comes to
    /// [`Workspace::on_git_read`].
    GitRead {
        /// The machine.
        machine: MachineId,
        /// The folder, on that machine.
        folder: PathBuf,
    },
    /// Look for the catalog's programs on `machine` with
    /// this exec there: the answer comes to [`Workspace::on_looked`].
    Look {
        /// The machine.
        machine: MachineId,
        /// The look.
        exec: yori_client::Exec,
    },
    /// Run `argv` on this machine, apart from the app (an editor opening a
    /// pin's folder, or a language file): nothing comes back but that it
    /// couldn't start or soon gave up.
    Open {
        /// The program and its arguments.
        argv: Vec<String>,
        /// What it opens.
        path: String,
    },
    /// Give `machine` the SSH address `ssh`, or take it away, through this
    /// machine's daemon: the answer comes to [`Workspace::on_ssh_set`].
    SetSsh {
        /// The machine.
        machine: MachineId,
        /// Its address, or none.
        ssh: Option<yori_client::SshAddress>,
    },
    /// Dial `machine` through its home relay from now on (`on`), or only at
    /// its addresses, through that machine's client:
    /// this home decides first, then the machine. The answer comes to
    /// [`Workspace::on_relay_set`].
    SetRelay {
        /// The machine.
        machine: MachineId,
        /// On, or off.
        on: bool,
    },
    /// Change `machine`'s `network.relay` setting in `config.toml` live:
    /// `Some(relay)` sets a custom relay or `"off"`, `None` resets to Yori's
    /// default hosted relays. The answer comes to [`Workspace::on_home_relay_set`].
    SetHomeRelay {
        /// The machine (this machine or an owned remote machine).
        machine: MachineId,
        /// Custom relay address / `"off"`, or `None` to reset to default.
        relay: Option<String>,
    },
    /// Rename `machine` to `name` here (`Workspace::on_named`).
    NameMachine {
        /// The machine.
        machine: MachineId,
        /// Its new name, as typed (trimmed): the daemon's rules decide.
        name: String,
    },
    /// Read `terminal`'s screen and scrollback on `machine` without attaching
    /// or taking control, for the read-only helper shells side panel.
    ReadShell {
        /// The terminal's machine.
        machine: MachineId,
        /// The helper terminal id.
        terminal: TerminalId,
        /// Number of scrollback lines requested.
        history: u32,
    },
    /// Ask `machine`'s daemon its usage ID and system (`Notice::UsageFacts`).
    UsageFacts {
        /// The machine to query.
        machine: MachineId,
    },
    /// Microphone pass-through start/stop/close operations (M10i).
    Mic(super::super::mic::MicEffect),
    /// Filesystem mutations, dropped OS uploads, and terminal file probes (M5w).
    FileOp(super::files::FileOpEffect),
    /// Local sandbox VM lifecycle, mounts, and cloning (M10j).
    Sandbox {
        /// Active watch stream epoch that authorized this mutation.
        epoch: u64,
        /// Daemon sandbox RPC to execute on the FIFO worker.
        effect: super::super::sandbox::SandboxEffect,
    },
}
