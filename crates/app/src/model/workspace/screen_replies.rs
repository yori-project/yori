//! Each pane's screen setup, and what its program's queries got from the
//! screen, sent back while the pane drives.

use super::super::layout::PaneId;
use super::super::pane::ScreenSetup;
use super::Workspace;

impl Workspace {
    /// Set up every pane's screen with `setup`, now and for panes made
    /// later. When the colour scheme changes, each program that asked
    /// (mode 2031) is told, while its pane drives.
    pub fn set_screen_setup(&mut self, setup: ScreenSetup) {
        self.setup_by_window(setup, &Default::default());
    }

    pub(crate) fn setup_by_window(
        &mut self,
        setup: ScreenSetup,
        custom: &std::collections::HashMap<crate::model::layout::WindowId, ScreenSetup>,
    ) {
        let scheme = |s: &ScreenSetup| s.answers.as_ref().map(|a| a.scheme);

        let ids: Vec<PaneId> = self.panes.keys().copied().collect();
        for id in ids {
            let Some(pane) = self.panes.get_mut(&id) else { continue };
            let current = self.layout.window_of_pane(id).and_then(|window| custom.get(&window)).unwrap_or(&setup);
            let changed = scheme(&pane.setup) != scheme(current);
            pane.set_setup(current);
            let report = if changed { pane.screen.color_scheme_report() } else { None };
            if let Some(report) = report {
                self.report_to(id, report);
            }
        }
        self.setup = setup;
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
        let pasting = self.pasting.as_ref().is_some_and(|p| p.pane == pane);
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
