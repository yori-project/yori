//! The voice: what the model decided it reads, and asking
//! whether it has finished. Its own module as the window's side of
//! reading aloud.

use super::App;
use std::time::{Duration, Instant};

/// How often the voice is asked whether it has finished, while it reads: the
/// echo mark goes within this of its last word.
const ECHO_CHECK: Duration = Duration::from_millis(250);

impl App {
    /// Tell the voice what the model decided: what to read, in
    /// place of anything being read, and when to stop. A harness build
    /// has no voice: the model's count is what it reads (`state`'s
    /// `echo`), and the voice never finishes by itself there.
    pub(super) fn speak(&mut self) {
        use crate::model::workspace::Say;
        for say in self.workspace.echo.take() {
            if cfg!(feature = "harness") {
                continue;
            }
            match say {
                Say::Echo(text) => {
                    self.voice.read(&text, self.settings.echo_voice.as_deref());
                    self.echo_due = Some(Instant::now() + ECHO_CHECK);
                }
                Say::Preview(text, voice) => {
                    self.voice.read(&text, voice.as_deref());
                    self.echo_due = Some(Instant::now() + ECHO_CHECK);
                }
                Say::Stop => self.voice.stop(),
            }
        }
    }

    /// Ask the voice whether it has finished, while the model has it
    /// reading: the echo mark goes when it has.
    pub(super) fn check_voice(&mut self, now: Instant) {
        if cfg!(feature = "harness") || self.workspace.echo.echoing().is_none() {
            self.echo_due = None;
            return;
        }
        if self.echo_due.is_none_or(|t| t <= now) {
            if self.voice.finished(now) {
                self.workspace.echo_finished();
                self.echo_due = None;
                self.redraw_now();
                return;
            }
            self.echo_due = Some(now + ECHO_CHECK);
        }
    }
}
