//! Local echo prediction (`predict`): where guesses are made and
//! drawn, checked against the screen and given up on in time.

use super::super::layout::PaneId;
use super::super::machines::Reach;
use super::super::pane::Pane;
use super::super::predict::{self, Key};
use super::super::settings::LocalEcho;
use super::Workspace;
use yori_client::InputMode;

impl Workspace {
    /// Whether the setting predicts on `pane`'s machine:
    /// - `remote`: on another machine whose network RTT is at least
    ///   [`predict::REMOTE_RTT`] OR whose observed keypress-to-echo latency is
    ///   at least [`predict::REMOTE_ECHO_LATENCY`] (covering LAN under load).
    /// - `always`: on every machine.
    /// - `off`: on none.
    fn predicts_on(&self, pane: &Pane) -> bool {
        match self.local_echo {
            LocalEcho::Off => false,
            LocalEcho::Always => true,
            LocalEcho::Remote => {
                if &pane.machine == self.machines.local_id() {
                    return false;
                }
                let now = std::time::Instant::now();
                let slow_echo = pane.echo_latency.is_some_and(|d| d >= predict::REMOTE_ECHO_LATENCY)
                    || pane.slow_echo_until.is_some_and(|until| until > now);
                self.machines.get(&pane.machine).is_some_and(|m| match m.shown_reach() {
                    Reach::Online { rtt, .. } => rtt >= predict::REMOTE_RTT || slow_echo,
                    _ => false,
                })
            }
        }
    }

    /// Whether `pane` may predict now, its frame up to date: the setting
    /// predicts on its machine, which answers; it drives and its terminal is
    /// live; nothing it sent was refused; no paste is going out; its PTY isn't
    /// in `NoEcho` (password) mode; libghostty-vt doesn't flag password input;
    /// the cursor is visible; and the view is at the bottom.
    ///
    /// Alternate screen, mouse tracking, and brief synchronized-output frame
    /// holds (mode 2026) are allowed: burst confirmation keeps non-echoing TUI
    /// / modal-editor command keys silent, while echoing prompts and insert
    /// modes feel local.
    pub fn may_predict(&self, pane: PaneId) -> bool {
        let Some(p) = self.panes.get(&pane) else { return false };
        let c = &p.frame.cursor;
        self.predicts_on(p)
            && p.is_driving()
            && p.status.takes_keys()
            && p.machine_note.is_none()
            && p.error.is_none()
            && self.pasting.is_none()
            && p.input_mode != InputMode::NoEcho
            && !c.password_input
            && c.visible
            && c.position.is_some()
            && p.screen.viewport_at_bottom()
    }

    /// `key` was sent to `pane`'s program at `now`: guess its echo, where
    /// that's safe. The frame is brought up to date first, so the guess is
    /// made against what the screen shows now.
    pub(super) fn guess(&mut self, pane: PaneId, key: Key, now: std::time::Instant) {
        let Some(p) = self.panes.get(&pane) else { return };
        if !self.predicts_on(p) {
            if p.predict.is_active()
                && let Some(p) = self.panes.get_mut(&pane)
            {
                p.predict.reset();
            }
            return;
        }
        if let Some(p) = self.panes.get_mut(&pane) {
            p.frame.update(&mut p.screen);
        }
        let may = self.may_predict(pane);
        if let Some(p) = self.panes.get_mut(&pane) {
            p.predict.typed(key, &p.frame, may, now);
        }
    }

    /// Output reached `pane`'s screen: check its guesses against it.
    pub(super) fn check_guesses(&mut self, pane: PaneId) {
        if !self.panes.get(&pane).is_some_and(|p| p.predict.is_active()) {
            return;
        }
        let changed = self.panes.get_mut(&pane).is_some_and(|p| p.frame.update(&mut p.screen));
        let may = self.may_predict(pane);
        if let Some(p) = self.panes.get_mut(&pane) {
            p.predict.check(&p.frame, may, changed, std::time::Instant::now());
        }
    }

    /// Give up on guesses whose echo hasn't come in time, at `now`.
    /// Whether anything drawn changed.
    pub fn expire_guesses(&mut self, now: std::time::Instant) -> bool {
        let mut changed = false;
        for p in self.panes.values_mut() {
            changed |= p.predict.expire(now);
        }
        changed
    }

    /// When a pane's guesses next change with time alone (given up on, or
    /// marked), after `now`; nothing while no pane has any.
    pub fn next_guess_due(&self, now: std::time::Instant) -> Option<std::time::Instant> {
        self.panes.values().filter_map(|p| p.predict.next_due(now)).min()
    }
}

#[cfg(test)]
mod tests;
