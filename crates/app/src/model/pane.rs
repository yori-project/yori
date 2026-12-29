//! One pane's terminal: its own `yori_vt::Screen`, fed the
//! bytes its attachment hears, the [`Frame`] it last drew from it,
//! and what the pane bar says about it.

mod announced;
mod control_words;
mod events;
mod heard;
mod input_error;
mod remark;
mod replies;
mod screen_setup;
mod seen;
mod size;
mod status;

use super::layout::PaneId;
use super::machines::MachineId;
use super::pane_find::PaneFind;
use super::predict::Predictor;
use super::render::Frame;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::panes;
pub use announced::{ANNOUNCED, Announced};
pub use control_words::called;
pub use heard::Heard;
pub use input_error::InputError;
pub use remark::{DriveAction, Offer, Remark};
pub use replies::{REPLY_BURST, REPLY_RATE, ReplyBudget, split_answers};
pub use screen_setup::ScreenSetup;
pub use seen::SeenPane;
pub use status::Status;
use yori_client::{Member, Presence, SessionId, Size, TerminalId};
use yori_vt::{Screen, Scroll};

/// The most of a program's copy kept for Echo to read: well
/// past what one echo speaks.
pub const ECHO_COPY: usize = 256 * 1024;
/// How long the pane bar marks a bell.
pub const BELL_MARK: std::time::Duration = std::time::Duration::from_millis(1500);

/// How long the pane bar says why an edit was refused and undone ("briefly").
pub const REFUSAL_MARK: std::time::Duration = std::time::Duration::from_secs(5);

/// One pane and its terminal.
pub struct Pane {
    /// The pane it was first shown in, whose name it keeps ([`Panes`]).
    ///
    /// [`Panes`]: super::panes::Panes
    pub id: PaneId,
    /// The machine its terminal is on.
    pub machine: MachineId,
    /// What its machine's state says in the pane bar while it isn't
    /// answering or is offline ("build isn't answering"),
    /// over what the pane's own status says.
    pub machine_note: Option<Said>,
    /// Its terminal, once started (or as `window-state.json` named it).
    pub terminal: Option<TerminalId>,
    /// The session its terminal belongs to, once known.
    pub session: Option<SessionId>,
    /// The terminal's name, once known.
    pub name: Option<String>,
    /// The program, as the daemon lists it.
    pub command: Option<String>,
    /// The pane's own copy of the terminal's screen, at the terminal's size.
    pub screen: Screen,
    /// What the pane last drew of it.
    pub frame: Frame,
    /// How its screens are set up.
    pub(super) setup: ScreenSetup,
    /// Where it is.
    pub status: Status,
    /// Who drives its terminal, whether this pane leads it (D26), who
    /// watches, looks and asks, as its attachment last said: the client
    /// crate's model, the same `yori attach` keeps.
    pub presence: Presence,
    /// The terminal's real size (its driver's).
    pub terminal_size: Size,
    /// The size of the pane itself, in cells: of the one that sizes the
    /// terminal, where several show it.
    pub cells: Size,
    /// The size last sent to the daemon, while driving.
    pub sent: Option<Size>,
    /// The title the program set, as the daemon lists it.
    pub title: Option<String>,
    /// The folder the program last reported (OSC 7), else the one it
    /// started in, as the daemon lists it.
    pub folder: Option<String>,
    /// Text being composed by an input method, drawn at the cursor and
    /// never sent; only while this pane drives.
    pub marked: Option<String>,
    /// Completed attachments, including reconnects. Each starts with one redraw.
    pub attachments: u64,
    /// Size messages received from the daemon on this attachment.
    #[cfg(feature = "harness")]
    pub size_events: u64,
    /// History from before it attached has been fed to its screen, for the
    /// first redraw to follow.
    history: bool,
    /// Bells rung since the pane was made.
    pub bells: u64,
    /// When the last bell rang: the pane bar marks it briefly.
    pub last_bell: Option<std::time::Instant>,
    /// A bell rang in the program's live output, not yet taken by the
    /// workspace for its sound and mark. History and redraws
    /// replay what was rung before, so they never set it.
    pub rang: bool,
    /// Its own screen's title starts with a spinner frame (taken
    /// to mean its agent is working), as of the last title its screen
    /// took, in the order the program wrote it: what a bell is weighed
    /// against, never the daemon's listed title, which comes on another
    /// channel and may lag the bell.
    pub screen_working: bool,
    /// A bell rang in the live output while [`Pane::screen_working`] was
    /// false, not yet taken by the workspace: a title-read agent that rings
    /// while not working needs you.
    pub rang_idle: bool,
    /// Its screen took a title with a spinner frame since the workspace
    /// last looked (a title-read agent working again), not yet taken.
    pub worked: bool,
    /// Notifications the program asked for in its live output (`OSC 9`,
    /// `OSC 777`; title and text as sent), not yet taken by the workspace;
    /// the latest few.
    pub notes: Vec<(String, String)>,
    /// It rang while its tab wasn't viewed, and its tab hasn't been viewed
    /// since: its tab has the bell mark (and an agent's
    /// sounds set it too).
    pub bell_unseen: bool,
    /// Its agent needed you or finished a turn while its tab wasn't viewed: its
    /// tab has the bell mark until its tab is viewed here, or that turn (this
    /// one) is seen on any of this person's devices, as its daemon lists it.
    pub agent_mark: Option<u64>,
    /// The highest turn of its agent this pane has told its daemon its
    /// person has seen, since it attached: said once a turn.
    pub told_seen: u64,
    /// Its program's own status as the daemon last said it, since this
    /// attachment's redraw: `state` is `None` while it has
    /// no record.
    pub agent: Option<yori_client::AgentStatus>,
    /// A change of that status the workspace hasn't taken yet, for its
    /// sound and mark.
    pub heard: Option<Heard>,
    /// Text the program wrote to the clipboard, not yet put there.
    pub copied: Vec<String>,
    /// What the program last wrote to the clipboard, which Echo reads
    /// when the app has no selection of its own: a program that has the mouse selects
    /// by itself and copies what it selected, so that is its selection.
    /// At most [`ECHO_COPY`] bytes of it.
    pub echo_copy: Option<String>,
    /// The last thing the daemon refused.
    pub error: Option<InputError>,
    /// `error` is a refusal of one input only (`Event::InputRefused`):
    /// nothing stays refused, so it goes once keys are sent again.
    pub error_passes: bool,
    /// Its budget for answers to its program's queries.
    pub reply_budget: ReplyBudget,
    /// Answers held while a paste into this pane is being sent, so none
    /// lands inside it; sent once it has ended.
    pub held_replies: Vec<u8>,
    /// Answers dropped: past the budget, or with too many waiting.
    pub replies_dropped: u64,
    /// Why an edit of its session's structure was refused and undone, and
    /// when: the pane bar says it briefly ([`REFUSAL_MARK`]).
    pub refused: Option<(Said, std::time::Instant)>,
    /// Its attach has been asked for (once per pane).
    pub attach_sent: bool,
    /// What its keys are guessed to echo, drawn before the echo comes: never
    /// sent, never in its screen.
    pub predict: Predictor,
    /// The note shown in the pane now, if any.
    pub announced: Option<Announced>,
    /// The daemon said keys typed here went nowhere: a
    /// first key that lost a race to take it, say. The workspace says so,
    /// as for any key typed into a pane someone else drives, and
    /// clears it.
    pub keys_went_nowhere: bool,
    /// Its terminal's address (`api/1`), once listed: what its notes name.
    pub address: Option<String>,
    /// What runs in its terminal's foreground, as the daemon lists it: the pane
    /// bar's icon.
    pub program: Option<yori_client::Program>,
    /// When output first came since its repository was last asked to be
    /// read: once it has been quiet for 2 s, it is read again.
    pub output_since: Option<std::time::Instant>,
    /// When output last came.
    pub output_at: Option<std::time::Instant>,
    /// The folder its branch and diff were last asked for in, while it was
    /// shown (`None`: not asked since it attached or was hidden).
    pub git_asked: Option<String>,
    /// Its find: what it looks for, and the field while open.
    pub find: PaneFind,
    /// Its terminal's PTY line-discipline input mode (`termios` `ICANON` and
    /// `ECHO`), as reported by the daemon (defaults to `Raw` on older daemons).
    pub input_mode: yori_client::InputMode,
    /// Timestamp of the oldest typed key awaiting echo, used to measure real
    /// end-to-end echo latency (network RTT + remote CPU/program load).
    pub pending_echo: Option<std::time::Instant>,
    /// Smoothed observed keypress-to-echo latency on this pane.
    pub echo_latency: Option<std::time::Duration>,
    /// Keep remote echo prediction active through brief fast echoes after a
    /// load spike so prediction does not flicker on and off.
    pub slow_echo_until: Option<std::time::Instant>,
    /// Whether the pane's screen was on the alternate screen after the last output.
    was_alt_screen: bool,
}

impl Pane {
    /// A pane of `cells`, for a terminal not started yet.
    pub fn new(id: PaneId, cells: Size) -> Pane {
        let cells = clamp(cells);
        Pane {
            id,
            machine: MachineId::new("local"),
            machine_note: None,
            terminal: None,
            session: None,
            name: None,
            command: None,
            screen: blank(cells, &ScreenSetup::default()),
            frame: Frame::new(),
            setup: ScreenSetup::default(),
            status: Status::Starting,
            presence: Presence::default(),
            terminal_size: cells,
            cells,
            sent: None,
            title: None,
            folder: None,
            marked: None,
            attachments: 0,
            #[cfg(feature = "harness")]
            size_events: 0,
            history: false,
            bells: 0,
            last_bell: None,
            rang: false,
            screen_working: false,
            rang_idle: false,
            worked: false,
            notes: Vec::new(),
            bell_unseen: false,
            agent_mark: None,
            told_seen: 0,
            agent: None,
            heard: None,
            copied: Vec::new(),
            echo_copy: None,
            error: None,
            error_passes: false,
            reply_budget: ReplyBudget::default(),
            held_replies: Vec::new(),
            replies_dropped: 0,
            refused: None,
            attach_sent: false,
            predict: Predictor::default(),
            announced: None,
            keys_went_nowhere: false,
            address: None,
            program: None,
            output_since: None,
            output_at: None,
            git_asked: None,
            find: PaneFind::default(),
            input_mode: yori_client::InputMode::Raw,
            pending_echo: None,
            echo_latency: None,
            slow_echo_until: None,
            was_alt_screen: false,
        }
    }

    /// The refusal the pane bar says now, if one is recent.
    pub fn refusal(&self) -> Option<&Said> {
        self.refused.as_ref().filter(|(_, at)| at.elapsed() < REFUSAL_MARK).map(|(why, _)| why)
    }

    /// What the pane bar says besides the title, if anything: why an edit
    /// was refused, briefly; else its machine's state when
    /// it isn't answering (keys not sent, once past the bound), else its
    /// own status's note.
    pub fn note(&self) -> Option<Said> {
        if let Some(why) = self.refusal() {
            return Some(why.clone());
        }
        match &self.machine_note {
            Some(_) if self.status.persistent_state().is_some() => self.status.note(),
            Some(_) if self.error == Some(InputError::KeysNotSent) => Some(InputError::KeysNotSent.words()),
            Some(note) => Some(note.clone()),
            None => self.status.note(),
        }
    }

    /// Whether this pane drives its terminal (D26: its person does, from
    /// any window).
    pub fn is_driving(&self) -> bool {
        self.presence.is_driving()
    }

    /// Whether this pane asks to drive now.
    pub fn is_asking(&self) -> bool {
        self.presence.is_asking()
    }

    /// Those who ask this pane, the driver, to drive, the first first: the
    /// card's, as [`Presence::askers`] keeps them.
    pub fn askers(&self) -> Vec<&Member> {
        self.presence.askers()
    }

    /// Whether the pane bar marks a bell now (for a moment after it rang).
    pub fn bell_shown(&self) -> bool {
        self.last_bell.is_some_and(|t| t.elapsed() < BELL_MARK)
    }

    /// The title the pane bar shows: the program's, else its command,
    /// else the terminal's name.
    pub fn shown_title(&self) -> Said {
        // Without the symbols an agent puts first (its spinner, `✳`):
        // everywhere a title is shown.
        self.title
            .as_deref()
            .map(super::sidebar::clean_title)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .or_else(|| self.command.clone())
            .or_else(|| self.name.clone())
            .map_or_else(|| panes::terminal().into(), |title| Theirs::name(title).into())
    }

    /// What the program's queries got from this pane's screen since the
    /// last call: for its input while the pane drives, else dropped.
    pub fn take_replies(&mut self) -> Vec<u8> {
        let (bytes, dropped) = self.screen.take_replies();
        self.replies_dropped += dropped as u64;
        bytes
    }

    /// Set up this pane's screens with `setup` (the theme's look), the
    /// screen it has now included.
    pub fn set_setup(&mut self, setup: &ScreenSetup) {
        if self.setup != *setup {
            self.setup = setup.clone();
            self.setup.apply(&mut self.screen);
        }
    }

    /// Scroll the pane's own view of its screen by `rows` (up is
    /// negative); output then doesn't move it until it's back at the
    /// bottom (each client's own scroll).
    pub fn scroll(&mut self, rows: isize) {
        if rows != 0 {
            self.screen.scroll_viewport(Scroll::Rows(rows));
        }
    }

    /// Back to the live screen, following output again (a key was sent).
    pub fn scroll_to_bottom(&mut self) {
        if !self.screen.viewport_at_bottom() {
            self.screen.scroll_viewport(Scroll::Bottom);
        }
    }
}

/// Tests only: who drives, named `name`, as a test lists them.
#[cfg(test)]
pub(crate) fn driver_for_tests(name: &str, is_you: bool, fingerprint: Option<yori_client::Fingerprint>) -> Member {
    let id = yori_client::MemberId::for_tests(if is_you { 1 } else { 2 });
    Member {
        id,
        name: name.into(),
        fingerprint,
        role: yori_client::Role::Owner,
        is_you,
        counted_as: None,
        this_connection: false,
    }
}

/// A size a screen can have.
fn clamp(size: Size) -> Size {
    Size::new(size.cols.clamp(1, yori_vt::MAX_COLS), size.rows.clamp(1, yori_vt::MAX_ROWS))
}

fn blank(size: Size, setup: &ScreenSetup) -> Screen {
    // A size within the limits always makes a screen; 1×1 is the floor.
    let mut screen = Screen::new(size.cols, size.rows).unwrap_or_else(|_| Screen::new(1, 1).expect("a 1×1 screen"));
    setup.apply(&mut screen);
    screen
}

#[cfg(test)]
mod tests;
