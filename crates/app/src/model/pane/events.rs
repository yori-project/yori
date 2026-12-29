//! What a pane takes in: what its attachment heard, and what its screen heard.

use super::control_words::called;
use super::{ECHO_COPY, Heard, InputError, Pane, Status, blank, clamp};
use crate::language::messages::panes;
use crate::language::{Said, Theirs};
use yori_client::{Event, Size};

/// Events counted over the lifetime of a pane.
#[derive(Default)]
pub struct AttachmentCounts {
    /// Changes of measurement or authority since the pane opened.
    pub(crate) resize_revision: u64,
    /// Completed attachments, including reconnects. Each starts with one redraw.
    pub attachments: u64,
    /// Size messages received from the daemon.
    #[cfg(feature = "harness")]
    pub size_events: u64,
}

impl Pane {
    /// Take in what the attachment heard. Whether anything shown changed.
    pub fn apply(&mut self, event: Event) -> bool {
        self.drop_unfit_guesses(&event);
        // Who is here, and what of it is news, as the client crate keeps
        // them for every client.
        if let Some(news) = self.presence.news(&event) {
            self.say_news(news);
        }
        self.presence.apply(&event);
        match event {
            Event::Size { cols, rows } => self.sized(cols, rows),
            // Before the first redraw: into a fresh screen, whose
            // scrollback it becomes. Nothing to draw until its redraw comes.
            Event::History(bytes) => {
                self.took_history(&bytes);
                return false;
            }
            Event::Redraw(bytes) => self.redrawn(&bytes),
            Event::Agent(status) => {
                self.heard = Heard::of(self.agent.as_ref(), &status);
                let idle =
                    matches!(status.state, Some(yori_client::AgentState::Idle | yori_client::AgentState::Done));
                self.predict.set_agent_prompt(idle);
                self.agent = Some(status);
            }
            Event::InputMode(mode) => self.input_mode_heard(mode),
            Event::Output(bytes) => self.took_output(&bytes),
            event @ (Event::Unreachable
            | Event::Reachable
            | Event::Exited(_)
            | Event::Lost
            | Event::Reconnecting
            | Event::Detached(_)) => self.status_heard(event),
            event @ (Event::KeysGoNowhere { .. }
            | Event::NotNow { .. }
            | Event::InputTakenAgain(_)
            | Event::InputRefused(_)
            | Event::Error(_)) => self.refusal_heard(event),
            // Who drives, leads, watches (the pane bar's initials), looks
            // (their avatars' strength) and asks (the card and the bar): the
            // presence, above.
            Event::Driver(_) | Event::Lead(_) | Event::Watchers(_) | Event::Looking(_) | Event::Asking(_)
            // The card follows `Asking`, in the daemon's order.
            | Event::ControlRequested(_)
            // How control moved and how asks ended: news, above.
            | Event::AskEnded(_)
            | Event::ControlMoved(_)
            | Event::AskWithdrawn { .. }
            | Event::MicBy(_)
            | Event::MicStopped(_)
            | Event::MicRecording(_)
            | Event::Approximate => {}
        }
        true
    }

    /// A screen made again or resized, someone else driving, or the
    /// terminal not live: no guess made before still fits.
    fn drop_unfit_guesses(&mut self, event: &Event) {
        let fits = match event {
            Event::Size { cols, rows } => clamp(Size::new(*cols, *rows)) == self.terminal_size,
            Event::Driver(member) => member.as_ref().is_some_and(|m| m.is_you),
            Event::Redraw(_)
            | Event::Unreachable
            | Event::Exited(_)
            | Event::Lost
            | Event::Reconnecting
            | Event::Detached(_) => false,
            _ => true,
        };
        if !fits {
            self.predict.reset();
        }
    }

    fn input_mode_heard(&mut self, mode: yori_client::InputMode) {
        self.input_mode = mode;
        if mode == yori_client::InputMode::NoEcho {
            self.predict.reset();
        }
    }

    /// The terminal's size, as the daemon says it.
    fn sized(&mut self, cols: u16, rows: u16) {
        #[cfg(feature = "harness")]
        {
            self.counts.size_events += 1;
        }
        let size = clamp(Size::new(cols, rows));
        if self.sizes_it() && self.sent.is_some_and(|sent| sent != size) {
            // The daemon confirming an earlier size while this pane
            // is being resized: the pane's own latest size stands,
            // already reflowed, and its confirmation follows.
            return;
        }
        self.terminal_size = size;
        let _ = self.screen.resize(size.cols, size.rows);
    }

    /// The terminal's history, before its first redraw.
    fn took_history(&mut self, bytes: &[u8]) {
        if self.counts.attachments > 0 {
            // Never after a redraw: its screen keeps its own.
            return;
        }
        if !std::mem::replace(&mut self.history, true) {
            self.screen = blank(self.terminal_size, &self.setup);
        }
        self.screen.feed(bytes);
    }

    /// The terminal's screen drawn anew: after its history, after a
    /// reconnect, or into a fresh screen. It is live from now on.
    fn redrawn(&mut self, bytes: &[u8]) {
        if std::mem::take(&mut self.history) {
            // The history's screen: its rows into its scrollback,
            // the redraw drawn below them.
            self.screen.end_history();
        } else if self.counts.attachments > 0 {
            // A reconnect: keep the scrollback, and leave and clear
            // the alternate screen first, as `yori attach` prepares
            // a window.
            if self.screen.alternate_screen() {
                self.screen.feed(b"\x1b[H\x1b[2J\x1b[?1049l");
            }
        } else {
            self.screen = blank(self.terminal_size, &self.setup);
        }
        self.screen.feed(bytes);
        self.find.screen_changed();
        self.counts.attachments += 1;
        self.status = Status::Live;
        self.take_screen_events(false);
        // Its status comes again after the redraw, if it has one;
        // what was seen is told again if its daemon doesn't have it.
        self.agent = None;
        self.told_seen = 0;
        self.input_mode = yori_client::InputMode::Raw;
        self.pending_echo = None;
        self.was_alt_screen = self.screen.alternate_screen();
    }

    /// The program's output, as it comes.
    fn took_output(&mut self, bytes: &[u8]) {
        self.predict.feed_output(bytes);
        self.feed_finding(bytes);
        self.take_screen_events(true);
        let alt = self.screen.alternate_screen();
        if alt != self.was_alt_screen {
            self.was_alt_screen = alt;
            self.predict.reset();
        }
        let now = std::time::Instant::now();
        if let Some(typed_at) = self.pending_echo.take() {
            let sample = now.saturating_duration_since(typed_at);
            // Ignore multi-second pauses (e.g. a silent command that printed much later).
            if sample <= std::time::Duration::from_secs(2) {
                if sample >= super::super::predict::REMOTE_ECHO_LATENCY {
                    self.slow_echo_until = Some(now + std::time::Duration::from_secs(5));
                }
                self.echo_latency = Some(match self.echo_latency {
                    // Fast attack on latency spikes (CPU load), gentle decay once smooth.
                    Some(prev) if sample > prev => (prev + sample) / 2,
                    Some(prev) => (prev * 7 + sample) / 8,
                    None => sample,
                });
            }
        }
        self.output_since.get_or_insert(now);
        self.output_at = Some(now);
    }

    /// How the terminal is: reachable or not, ended, or detached. Nobody
    /// drives or asks once it has ended: the presence, above.
    fn status_heard(&mut self, event: Event) {
        match event {
            Event::Unreachable => self.status = Status::Unreachable,
            Event::Reachable => self.status = Status::Live,
            Event::Exited(code) => {
                self.status = Status::Exited(code);
                self.agent = None;
            }
            Event::Lost => {
                self.status = Status::Lost;
                self.agent = None;
            }
            Event::Reconnecting => self.status = Status::Reconnecting,
            // Its machine's reach may have said why first, in the app's own
            // words: the attachment, ending after, only says it again.
            Event::Detached(_) if matches!(self.status, Status::Detached(Some(_))) => {}
            Event::Detached(why) => self.status = Status::Detached(why.map(Said::AsSent)),
            // `apply` passes only the terminal's status here.
            other => unreachable!("not the terminal's status: {other:?}"),
        }
    }

    /// Keys or input refused, or let through again, and the daemon's errors.
    fn refusal_heard(&mut self, event: Event) {
        match event {
            // Keys that went nowhere, as the daemon told it.
            Event::KeysGoNowhere { .. } => self.keys_went_nowhere = true,
            // "Not now" still holds: the daemon's value, in the words its
            // refusal had.
            Event::NotNow { by, seconds } => {
                let ask_again = panes::ask_again(called(Some(&by.name)), Theirs::number(seconds));
                self.error = Some(InputError::Said(ask_again.into()));
                self.error_passes = false;
            }
            // The refusal it ends goes: keys reach the program again.
            Event::InputTakenAgain(_) => self.error = None,
            Event::InputRefused(why) => {
                self.error = Some(InputError::Said(Said::AsSent(why)));
                self.error_passes = true;
            }
            Event::Error(why) => self.error_heard(why),
            // `apply` passes only refusals and errors here.
            other => unreachable!("not a refusal or an error: {other:?}"),
        }
    }

    /// An error the daemon said.
    fn error_heard(&mut self, why: String) {
        if self.status == Status::Reconnecting {
            // Refused while attaching again: nothing more comes.
            self.status = Status::Failed(panes::attach_again_failed(Said::AsSent(why)).into());
            return;
        }
        self.error = Some(InputError::of(why, self.machine_note.is_some()));
        self.error_passes = false;
    }

    /// What the screen heard; `live` for the program's output as it comes
    /// (not history or a redraw, which replay what was rung before).
    fn take_screen_events(&mut self, live: bool) {
        for event in self.screen.take_events() {
            match event {
                // The daemon lists both, and the pane bar shows its
                // (`Workspace::on_sessions`).
                // The title is read here only for whether its agent works,
                // in order with its bells.
                yori_vt::Event::Title(title) => self.titled(&title),
                yori_vt::Event::Cwd(_) => {}
                yori_vt::Event::Bell => self.rung(live),
                yori_vt::Event::Notify { title, body } => self.notified(live, title, body),
                yori_vt::Event::ClipboardWrite(text) => self.clipboard_written(text),
                // The app's screens never take status reports: the daemon
                // does, and says what it keeps.
                yori_vt::Event::Status(_) => {}
            }
        }
    }

    /// The program set its title: whether its agent works.
    fn titled(&mut self, title: &str) {
        self.screen_working = super::super::sidebar::title_working(Some(title));
        // Working again: a bell before it in this output is
        // answered already; one after it counts afresh.
        if self.screen_working {
            self.worked = true;
            self.rang_idle = false;
        }
    }

    /// The program rang its bell.
    fn rung(&mut self, live: bool) {
        self.bells += 1;
        self.last_bell = Some(std::time::Instant::now());
        self.rang |= live;
        self.rang_idle |= live && !self.screen_working;
    }

    /// The program asked for a notification. Only what the program writes
    /// now notifies: history and a redraw replay what it asked for before.
    fn notified(&mut self, live: bool, title: String, body: String) {
        if !live {
            return;
        }
        if self.notes.len() >= 4 {
            self.notes.remove(0);
        }
        self.notes.push((title, body));
    }

    /// The program wrote to the clipboard. Only a driving pane's program
    /// reaches this person's clipboard; a watcher's stays theirs.
    fn clipboard_written(&mut self, text: String) {
        if !self.is_driving() {
            return;
        }
        // Bounded: only the latest few wait for the window.
        if self.copied.len() >= 4 {
            self.copied.remove(0);
        }
        // And what Echo reads next, with no selection of the
        // app's own.
        let end = (0..=text.len().min(ECHO_COPY)).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
        self.echo_copy = Some(text[..end].to_string()).filter(|t| !t.trim().is_empty());
        self.copied.push(text);
    }
}
