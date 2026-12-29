//! Each pane's screen setup, and what its program's queries got from the
//! screen, sent back while the pane drives.

use super::super::layout::PaneId;
use super::super::pane::ScreenSetup;
use super::Workspace;

impl Workspace {
    /// The current window's defaults, including panes it opens later.
    pub fn set_screen_setup(&mut self, setup: ScreenSetup) {
        if self.win().screen_setup != setup {
            self.win_mut().screen_setup = setup;
            self.sync_screens(self.layout.current());
        }
    }

    /// A moved pane may have changed scheme without changing its size.
    pub(super) fn sync_screens(&mut self, window: crate::model::layout::WindowId) {
        let ids: Vec<_> = self.layout.tabs_in(window).iter().flat_map(|t| t.root.panes()).collect();
        let scheme = |s: &ScreenSetup| s.answers.as_ref().map(|a| a.scheme);
        for id in ids {
            let Some(pane) = self.panes.get_mut(&id) else { continue };
            let setup = &self.windows[&window].screen_setup;
            let changed = scheme(&pane.setup) != scheme(setup);
            pane.set_setup(setup);
            if changed && let Some(report) = pane.screen.color_scheme_report() {
                self.report_to(id, report);
            }
        }
    }

    /// Send what `pane`'s program's queries got from its screen:
    /// while it drives; a watching pane's answers are dropped.
    pub(super) fn send_replies(&mut self, pane: PaneId) {
        #[cfg(test)]
        let now = self.replies_at.unwrap_or_else(std::time::Instant::now);
        #[cfg(not(test))]
        let now = std::time::Instant::now();
        self.send_replies_at(pane, now);
    }

    /// As [`Workspace::send_replies`], at `now`: within the pane's budget
    /// (whole answers that fit go, the rest are dropped and counted), and
    /// held while a paste into the pane is being sent, so no answer lands
    /// inside it (mode 2048's size reports too).
    fn send_replies_at(&mut self, pane: PaneId, now: std::time::Instant) {
        let pasting = self.pasting.as_ref().is_some_and(|p| self.panes.are_one(p.pane, pane));
        let Some(p) = self.panes.get_mut(&pane) else { return };
        let mut replies = std::mem::take(&mut p.held_replies);
        replies.extend(p.take_replies());
        if replies.is_empty() {
            return;
        }
        if !(p.status.takes_keys() && p.is_driving()) {
            // A watcher's answers go nowhere.
            return;
        }
        if pasting {
            let mut held = Vec::new();
            for answer in super::super::pane::split_answers(&replies) {
                if held.len() + answer.len() <= yori_vt::MAX_PENDING_REPLIES {
                    held.extend_from_slice(answer);
                } else {
                    p.replies_dropped += 1;
                }
            }
            p.held_replies = held;
            return;
        }
        let mut out = Vec::with_capacity(replies.len());
        for answer in super::super::pane::split_answers(&replies) {
            if p.reply_budget.spend(now, answer.len()) {
                out.extend_from_slice(answer);
            } else {
                p.replies_dropped += 1;
            }
        }
        if !out.is_empty() {
            self.report_to(pane, out);
        }
    }
}
