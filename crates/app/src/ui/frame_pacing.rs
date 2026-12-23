//! When frames are drawn: at most one a display refresh while output
//! keeps coming, an echo in the next frame, the cursor's blink, and the
//! causes `state` says each frame had. Its own module as the event loop's
//! pacing, apart from drawing.

use super::App;
use crate::model::layout::PaneId;
use std::time::{Duration, Instant};
use winit::event_loop::ActiveEventLoop;

/// The shortest time between two frames while output keeps coming, when
/// the display doesn't say its refresh rate.
pub(super) const FRAME: Duration = Duration::from_micros(16_667);

/// Output arriving within this window after a keypress in its pane is treated
/// as that key's echo and drawn immediately (at most one immediate draw per
/// keypress, keeping sustained floods paced to one frame per refresh).
pub(super) const ECHO_FAST_PATH: Duration = Duration::from_millis(250);

/// Half a blink of the cursor.
const BLINK: Duration = Duration::from_millis(530);

const CAUSES_KEPT: usize = 8;

impl App {
    /// The focused pane, when it drives and its cursor asks to blink: the
    /// cursor blinks only then, while the window has focus, and for 30 s
    /// after the last output or input.
    pub(super) fn blink_wanted(&self, now: Instant) -> bool {
        self.ui().focused
            && now.duration_since(self.activity) < self.blink_for
            && self.workspace.layout.focused().and_then(|p| self.workspace.panes.get(&p)).is_some_and(|p| {
                let c = p.frame.cursor;
                p.is_driving() && p.status.takes_keys() && c.blinking && c.visible && c.position.is_some()
            })
    }

    pub(super) fn blink_on(&self, now: Instant) -> bool {
        !self.blink_wanted(now)
            || (now.duration_since(self.blink_epoch).as_millis() / BLINK.as_millis()).is_multiple_of(2)
    }

    /// When the cursor next changes (blinks, or stops blinking).
    pub(super) fn next_blink(&self, now: Instant) -> Option<Instant> {
        if !self.blink_wanted(now) {
            return None;
        }
        let halves = now.duration_since(self.blink_epoch).as_millis() / BLINK.as_millis() + 1;
        let next = self.blink_epoch + BLINK * halves as u32;
        Some(self.activity.checked_add(self.blink_for).map_or(next, |end| next.min(end)))
    }

    /// Output or input: the cursor shows, and blinks again from now.
    pub(super) fn active(&mut self) {
        let now = Instant::now();
        self.activity = now;
        self.blink_epoch = now;
    }

    /// Ask for a frame: now, or once a display refresh has passed since the last.
    /// Ask the window acted in for a frame (what a key, a click or a
    /// command there changed); [`App::redraw_all`] when every window shows
    /// the change, [`App::redraw_in`] for one other.
    pub(super) fn redraw(&mut self) {
        self.redraw_in(self.ui_current);
    }

    /// Ask every window for a frame now, whatever the pacing: a timer's
    /// (a mark going, the spinner turning, the cursor's blink).
    pub(super) fn redraw_now(&mut self) {
        self.asks += 1;
        for ui in self.wins.values_mut() {
            ui.frame_due = None;
            if let Some(s) = &ui.surface {
                s.window.request_redraw();
                ui.frame_asked = true;
            }
        }
    }

    /// A timer's frame: every window's, now, and which timer asked.
    pub(super) fn timer_frame(&mut self, why: &str) {
        self.redraw_now();
        self.because(why);
    }

    /// Note what asked for the next frame: `perf.frame_causes` says it
    /// with the frame, so a frame nobody expected explains itself
    /// (client.md, Idle). A few a frame are kept, each once.
    pub(super) fn because(&mut self, why: &str) {
        self.asks_noted = self.asks;
        if std::mem::take(&mut self.asked_drawn) {
            self.asked_by.clear();
        }
        if self.asked_by.len() < CAUSES_KEPT && !self.asked_by.iter().any(|w| w == why) {
            self.asked_by.push(why.to_string());
        }
    }

    /// Do `what`, and if it asked for a frame and didn't say why itself,
    /// note that `why` did.
    pub(super) fn noting<R>(&mut self, why: &str, what: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.asks;
        let r = what(self);
        if self.asks != before && self.asks_noted != self.asks {
            self.because(why);
        }
        r
    }

    /// One turn of the event loop: `what`, noted as `why` if it asked for
    /// a frame, then a drop-down list closed in a window showing another
    /// tab than settings (whatever showed it, no list is left taking
    /// keys from another tab), and the OS windows brought in line with the
    /// model. A
    /// window that drew an older model asks for a frame then
    /// ([`App::redraw_stale`]): noted as the model's change only when
    /// nothing in the turn said why already.
    pub(super) fn turn(&mut self, event_loop: &ActiveEventLoop, why: &str, what: impl FnOnce(&mut Self)) {
        let before = self.asks;
        self.noting(why, what);
        self.check_panel_source();
        let said = self.asks != before;
        self.workspace.close_hidden_dropdowns();
        self.sync_windows(event_loop);
        self.sync_extensions();
        if said {
            self.asks_noted = self.asks;
        } else if self.asks != before {
            self.because("the model changed");
        }
    }

    /// The display's refresh, from its rate where the platform says it.
    pub(super) fn measure_refresh(&mut self) {
        let rate = self
            .ui()
            .surface
            .as_ref()
            .and_then(|s| s.window.current_monitor())
            .and_then(|m| m.refresh_rate_millihertz());
        self.refresh = match rate {
            Some(mhz) if mhz >= 20_000 => Duration::from_secs_f64(1000.0 / f64::from(mhz)),
            _ => FRAME,
        };
    }

    /// Input was queued for `pane`'s program at `at`: flush it to the client
    /// thread immediately so it leaves the machine before any redraw/VSync wait.
    /// If a predicted character was drawn, present it right away; otherwise
    /// avoid scheduling an empty timer redraw and draw as soon as the echo lands.
    pub(super) fn sent_input(&mut self, pane: PaneId, at: Instant) {
        self.hand_over_effects();
        self.bridge.flush();
        self.typed = Some((pane, at));
        self.keys.push_back((pane, at, false));
        // Drawn as predicted: in the next frame, now, with
        // no wait for an echo that is a round trip away.
        if self.workspace.panes.get_mut(&pane).is_some_and(|p| p.predict.take_drawn()) {
            self.predicted_keys.push_back(at);
            self.redraw_now_in(self.ui_current);
            return;
        }
        // Only redraw now if the model itself changed visually (e.g. a
        // scrolled-back pane jumped back to live, or the cursor was blinked off).
        if self.ui().drawn != self.workspace.version {
            self.redraw();
        }
    }
}
