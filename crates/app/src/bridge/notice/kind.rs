//! Which notice is which: its group, for the window's handlers, and its
//! kind in a few words, for what `perf.frame_causes` says asked for a frame
//! (client.md, Idle).

use super::Notice;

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
    Handover(_) => "notice: checked handover", Window;
    Connected { .. } => "notice: connected", Daemon;
    Unavailable(_) => "notice: the daemon unavailable", Daemon;
    Sessions(_) => "notice: this machine's sessions", Window;
    Machines(_) => "notice: the machines", Machine;
    Reach { .. } => "notice: a machine's reach", Window;
    MachineConnected { .. } => "notice: a machine connected", Machine;
    Build { .. } => "notice: a machine's build", Machine;
    OpenAsked(..) => "notice: open in app", Machine;
    FilesNotRead { .. } => "notice: the files a machine's daemon didn't read", Machine;
    Updated { .. } => "notice: a machine updated", Machine;
    LatestRelease(_) => "notice: the latest release", Daemon;
    ThisRelay(_) => "notice: this machine's relay", Daemon;
    RelaySet { .. } => "notice: a machine's relay turned", Daemon;
    HomeRelay { .. } => "notice: a machine's home relay", Machine;
    HomeRelaySet { .. } => "notice: a machine's home relay set", Daemon;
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
    Written { .. } => "notice: a file saved", Files;
    ViewerWork(_) => "notice: a viewer's text highlighted or previewed", Files;
    PinsEdited { .. } => "notice: the pins edited", Files;
    Started { .. } => "notice: a terminal started", Answer;
    ForkRefused { .. } => "notice: a conversation fork was refused", Answer;
    ForkUnknown { .. } => "notice: a conversation fork's outcome is unknown", Answer;
    AttachFailed { .. } => "notice: an attach failed", Answer;
    EndChecked { .. } => "notice: an end was answered", Answer;
    ChecksEnds { .. } => "notice: whether a machine checks ends", Machine;
    SessionPrivacyKnown { .. } => "notice: whether session privacy is known", Machine;
    Removed { .. } => "notice: a terminal was removed", Machine;
    Kept(..) => "notice: a machine kept", Answer;
    Connect(_) => "notice: the add-a-machine card", Feature;
    Share(_) => "notice: sharing", Feature;
    History(_) => "notice: history", Feature;
    Chat(_) => "notice: chat", Feature;
    Worktrees(_) => "notice: worktrees", Feature;
    Forwards(_) => "notice: forwards", Feature;
    Setup(_) => "notice: a machine's setup", Feature;
    Git { .. } => "notice: a git job's answer", Feature;
    Queue { .. } => "notice: a pane's queue", Feature;
    NotOpened(_) => "notice: something not opened", Answer;
    SshSet { .. } => "notice: a machine's ssh address", Feature;
    Looked { .. } => "notice: a look at a machine's programs", Window;
    GitChecked { .. } => "notice: whether a machine has git", Feature;
    GitRead { .. } => "notice: a git read's answer", Window;
    ShellRead { .. } => "notice: a shell log read", Window;
    UsageFacts { .. } => "notice: a machine's usage facts", Window;
    AppBridgeAsk(..) => "notice: an app-bridge call", Window;
    BrowserAsk { .. } => "notice: a browser agent call", Feature;
    BrowserCdpOpen { .. } => "notice: a browser CDP stream open", Feature;
    BrowserCdpClosed { .. } => "notice: a browser CDP stream closed", Feature;
    BrowserCdpNewPage(_) => "notice: a browser CDP new page", Feature;
    TailRemoteProbed { .. } => "notice: a TailRemote probe result", Feature;
    MicSupported(..) => "notice: whether a machine supports mic", Machine;
    MicStarted(..) => "notice: microphone started", Window;
    FileOp(_) => "notice: a file operation finished", Window;
    Sandbox(_) => "notice: local sandbox VM", Feature;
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
