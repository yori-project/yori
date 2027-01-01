//! What the event loop does before it waits: the layout saved when due,
//! effects handed on, marks and titles brought up to date, and the next
//! wake set. Its own module as the loop's one place to schedule.

use super::App;
use crate::model::pane::{ANNOUNCED, BELL_MARK, REFUSAL_MARK};
use std::time::{Duration, Instant};
use winit::event_loop::{ActiveEventLoop, ControlFlow};

/// The most often `window-state.json` is written.
const SAVE_EVERY: Duration = Duration::from_secs(1);

/// How soon to try again to hand the client thread effects it had no room for.
const BACKLOG_RETRY: Duration = Duration::from_millis(5);

impl App {
    /// Sizes are sent after a frame: with none coming, send them now.
    fn send_resizes_without_a_frame(&mut self) {
        // A reload can finish measuring during the last redraw. Its effects
        // reach this queue after that frame has already been presented.
        if self.resizes.is_empty() {
            return;
        }
        let coming = self
            .wins
            .values()
            .any(|ui| ui.surface.is_some() && !ui.occluded && (ui.frame_asked || ui.frame_due.is_some()));
        if !coming {
            self.send_resizes();
        }
    }

    /// What the platform said of the locks meanwhile (on Wayland our
    /// keyboard's events come on winit's connection and are read here
    /// too: the seat, its keyboard, then its state, before any key).
    fn read_locks(&mut self) {
        if let Some(locks) = self.locks.as_mut() {
            self.modifiers.locks = locks.now();
        }
    }

    /// Save what changed: a close at once, so that a crash can't bring it
    /// back, anything else at most every [`SAVE_EVERY`].
    fn save_when_due(&mut self, now: Instant) {
        if self.workspace.take_close_asked() {
            self.save_due = Some(now);
        } else if self.workspace.layout_changed && self.save_due.is_none() {
            let next = self.last_save.map(|t| t + SAVE_EVERY).unwrap_or(now);
            self.save_due = Some(next.max(now));
        }
        if self.save_due.is_some_and(|t| t <= now) {
            self.save_now();
        }
    }

    pub(super) fn about_to_wait_in(&mut self, event_loop: &ActiveEventLoop) {
        self.reopen_once_updated();
        self.quit_if_asked(event_loop);
        if self.quitting {
            return;
        }
        self.read_locks();
        self.end_drag_under_overlay();
        self.take_os_drops();
        self.report_focus();
        self.sync_ime();
        self.take_copies();
        self.play_sounds();
        let was_reconnecting = matches!(self.workspace.mic.phase, crate::model::mic::MicPhase::Reconnecting { .. });
        let mic_due = self.workspace.mic_turn(Instant::now());
        if was_reconnecting && mic_due.is_none() {
            self.redraw_all();
        }
        // The pane bars' git reads: a deadline only while
        // a pane's output is waiting to be quiet, or a read for its time.
        let bar_due = self.workspace.bar_turn(Instant::now());
        // Who has access, read again at most once a second.
        let share_due = self.workspace.share_turn(Instant::now());
        let shells_due = self.workspace.shells_turn(Instant::now());
        let find_due = self.find_turn(Instant::now());
        let usage_due = self.usage_turn(Instant::now());
        self.language_font_turn();
        self.hand_over_effects();
        self.speak();
        self.sync_mic();
        self.show_notifications();
        self.send_resizes_without_a_frame();
        // What the client thread has no room for yet stays queued, in order;
        // try again shortly (a timer only while something is waiting).
        let flushed = self.bridge.flush();
        // A paste's next pieces once the last ones have gone to the client
        // thread: its queues never fill; a turn soon after for the rest.
        let pasting = if self.workspace.is_pasting() {
            if flushed {
                self.workspace.pump_paste();
                self.hand_over_effects();
                self.bridge.flush();
            }
            self.workspace.is_pasting().then(|| Instant::now() + BACKLOG_RETRY)
        } else {
            None
        };
        let backlog = (!flushed).then(|| Instant::now() + BACKLOG_RETRY).or(pasting);
        let now = Instant::now();
        self.save_when_due(now);
        // Each window's paced frame, when it's due.
        let pictures = earliest(self.pictures_turn(now), self.animations_due(now));
        let frames = self.frames_due(now);
        // The cursor's blink, and a frame held too long: a frame each.
        if self.blink_due.is_some_and(|t| t <= now) || self.hold_due.is_some_and(|t| t <= now) {
            let why =
                if self.blink_due.is_some_and(|t| t <= now) { "the cursor's blink" } else { "a held frame's limit" };
            self.blink_due = None;
            self.hold_due = None;
            self.timer_frame(why);
        }
        // Wake only for what's due: a frame while output keeps coming, a
        // layout write, the cursor's blink, a held frame's limit. With
        // none, wait for the OS or the client.
        // The voice, asked now and then whether it has finished.
        self.check_voice(now);
        // A bell's mark, shown for a moment: one frame to take it away.
        if self.bell_due.is_some_and(|t| t <= now) {
            self.bell_due = None;
            self.timer_frame("a bell's mark going");
        }
        let marks = self.workspace.panes.values().filter_map(|p| p.last_bell).map(|t| t + BELL_MARK);
        self.bell_due = marks.filter(|t| *t > now).min();
        // A refused edit's reason, said briefly: one frame to take it away.
        if self.refusal_due.is_some_and(|t| t <= now) {
            self.refusal_due = None;
            self.timer_frame("a refusal's note going");
        }
        let refusals = self.workspace.panes.values().filter_map(|p| p.refused.as_ref()).map(|(_, t)| *t + REFUSAL_MARK);
        self.refusal_due = refusals.filter(|t| *t > now).min();
        // A note about control, said for 3 s: one frame to
        // take it away.
        if self.note_due.is_some_and(|t| t <= now) {
            self.note_due = None;
            self.timer_frame("a note about control going");
        }
        let notes = self.workspace.panes.values().filter_map(|p| p.announced.as_ref()).map(|a| a.at + ANNOUNCED);
        self.note_due = notes.filter(|t| *t > now).min();
        // A guess whose echo hasn't come in time is dropped, or one not yet
        // confirmed is marked: one frame then. Nothing is due
        // while no pane has a guess.
        if self.guess_due.is_some_and(|t| t <= now) {
            self.guess_due = None;
            self.workspace.expire_guesses(now);
            self.timer_frame("a guess given up on or marked");
        }
        self.guess_due = self.workspace.next_guess_due(now);
        // What each machine said, for the next launch, off this thread.
        for cached in self.workspace.take_cache_writes() {
            self.cache.write(cached);
        }
        // A machine forgotten: shown no more at the next launch.
        for machine in self.workspace.take_cache_forgets() {
            self.cache.forget(machine);
        }
        // A machine's "offline · seen 3 min ago" turning 4: one frame then.
        if self.seen_due.is_some_and(|t| t <= now) {
            self.seen_due = None;
            self.timer_frame("a machine's last seen moving on");
        }
        // The Agents view shown: a row's "2m" moving on, a frame then; no timer
        // while it isn't shown.
        if self.age_due.is_some_and(|t| t <= now) {
            self.age_due = None;
            self.timer_frame("an agent's age moving on");
        }
        self.age_due = self.next_agent_age(now);
        let window_due = earliest(self.window_turn(now), self.quit_waits_until(now));
        // A tab or a group held at or past an end of the strip: it scrolls.
        let edge_due = self.strip_edge_turn(now);
        self.update_spinner(now);
        let wall = std::time::SystemTime::now();
        self.seen_due =
            self.workspace.machines.next_change(wall).map(|at| now + at.duration_since(wall).unwrap_or_default());
        let due = [
            pictures,
            frames,
            self.save_due,
            backlog,
            self.blink_due,
            self.hold_due,
            self.bell_due,
            self.echo_due,
            self.copy_due,
            self.refusal_due,
            self.note_due,
            self.seen_due,
            self.age_due,
            window_due,
            self.spin_due,
            earliest(edge_due, self.quick_actions_turn(now)),
            self.guess_due,
            bar_due,
            share_due,
            shells_due,
            find_due,
            usage_due,
            mic_due,
        ]
        .into_iter()
        .flatten()
        .min();
        self.wakes_at = if self.bridge.more() { Some(now) } else { due };
        event_loop.set_control_flow(match due {
            // Output still waiting in a pane's queue: straight round again.
            _ if self.bridge.more() => ControlFlow::Poll,
            Some(t) => ControlFlow::WaitUntil(t),
            None => ControlFlow::Wait,
        });
    }

    fn update_spinner(&mut self, now: Instant) {
        // An agent working, shown: its spinner turns and its time counts.
        if self.spin_due.is_some_and(|t| t <= now) {
            self.spin_due = None;
            self.timer_frame("an agent's spinner");
        }
        // So does the add-a-machine card's while a run's step is under way,
        // and a machine's mark while it moves to a direct path.
        let working = self.workspace.connect.spinning()
            || self.workspace.machines.any_moving()
            || self.workspace.setup_spins()
            || self.workspace.sandbox_spins()
            || self.workspace.browser_spins()
            || (self.workspace.outside().first(crate::model::blocks::Block::Agents).is_some()
                && crate::model::sidebar::agents(&self.workspace)
                    .iter()
                    .any(|a| a.state == yori_client::agents::State::Working));
        self.spin_due = match (working, self.spin_due) {
            (false, _) => None,
            (true, Some(t)) => Some(t),
            (true, None) => Some(now + Duration::from_millis(125)),
        };
    }

    /// Quit, if that was asked for and no snippet being written holds it, or
    /// if one did and has let it go; once the closes under way are done.
    fn quit_if_asked(&mut self, event_loop: &ActiveEventLoop) {
        let was_going = self.quit_since.is_some();
        let asked = std::mem::take(&mut self.quit_asked);
        self.settle_quit(asked);
        if self.quit_since.is_some() != was_going {
            self.show_second_starts();
        }
        if self.quit_since.is_some() && self.quit_waits_until(Instant::now()).is_none() {
            self.quit(event_loop);
        }
        if asked {
            self.redraw_all();
        }
    }

    /// Whether a quit goes on, `asked` for now or held until now: since when it
    /// may, or no longer.
    fn settle_quit(&mut self, asked: bool) {
        let may_go = asked && self.workspace.may_quit();
        if asked && !may_go {
            self.quit_since = None;
        }
        match self.workspace.take_quit() {
            Some(false) => {
                self.quit_since = None;
                self.reopen.forget();
            }
            held if may_go || held == Some(true) => {
                self.quit_since.get_or_insert_with(Instant::now);
            }
            _ => {}
        }
    }

    /// Until when a quit waits for the closes under way, while one does.
    fn quit_waits_until(&self, now: Instant) -> Option<Instant> {
        self.quit_since.and_then(|asked| self.workspace.quit_waits_until(asked, now))
    }

    /// When a row of the Agents view next says another "2m", while the view
    /// is shown.
    fn next_agent_age(&self, now: Instant) -> Option<Instant> {
        if !self.workspace.agents_view_shown() || self.ui().occluded {
            return None;
        }
        crate::model::agent_list::in_window(&self.workspace)
            .iter()
            .filter(|a| a.state != yori_client::agents::State::Exited)
            .filter_map(|a| a.held)
            .map(crate::model::agents_view::until_next_age)
            .min()
            .map(|d| now + d + Duration::from_millis(5))
    }
}

fn earliest(a: Option<Instant>, b: Option<Instant>) -> Option<Instant> {
    a.into_iter().chain(b).min()
}
