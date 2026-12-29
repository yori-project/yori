//! Each pane's screen setup, and what its program's queries got from the
//! screen, sent back while the pane drives.

use super::super::layout::PaneId;
use super::super::pane::ScreenSetup;
use super::Workspace;

impl Workspace {
    /// The current window's defaults, including panes it opens later.
    #[cfg(test)]
    pub fn set_screen_setup(&mut self, setup: ScreenSetup) {
        self.set_node_screens(setup, Default::default())
    }

    pub(crate) fn set_node_screens(
        &mut self,
        setup: ScreenSetup,
        nodes: std::collections::HashMap<crate::model::blocks::NodeId, ScreenSetup>,
    ) {
        if self.win().screen_setup != setup || self.win().node_screens != nodes {
            self.win_mut().node_screens = nodes;
            self.win_mut().screen_setup = setup;
            self.sync_screens();
        }
    }

    /// A moved pane may have changed scheme without changing its size.
    pub(super) fn sync_screens(&mut self) {
        let mut owners = std::collections::HashMap::new();
        for (window, state) in self.windows().filter(|(_, s)| !s.node_screens.is_empty()) {
            let Some(placement) = self.placement_of(window) else { continue };
            for tab in self.layout.tabs_in(window) {
                if let Some(view) = self.sizing_group(window, placement.views(), tab) {
                    owners.extend(tab.root.panes().into_iter().map(|p| (p, view.node().clone())));
                }
            }
            owners.extend(self.panes_in_blocks(state).into_iter().map(|(node, p)| (p, node)));
        }
        let views: Vec<_> = self
            .windows()
            .flat_map(|(window, state)| {
                let tabs = self.layout.tabs_in(window).into_iter().flat_map(|tab| tab.root.panes());
                let blocks = state.block_panes.given().map(|(_, pane, _)| pane);
                tabs.chain(blocks).map(move |pane| (window, pane))
            })
            .collect();
        let scheme = |s: &ScreenSetup| s.answers.as_ref().map(|a| a.scheme);
        for &(window, id) in &views {
            // Several views share one screen. Its last used view owns the setup.
            if !self.panes.sizes(id, views.iter().map(|(_, pane)| *pane)) {
                continue;
            }
            let Some(pane) = self.panes.get_mut(&id) else { continue };
            let state = &self.windows[&window];
            let setup = owners.get(&id).and_then(|n| state.node_screens.get(n)).unwrap_or(&state.screen_setup);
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
