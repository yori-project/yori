//! Each pane's screen setup, and what its program's queries got from the
//! screen, sent back while the pane drives.

use super::super::layout::PaneId;
use super::super::pane::ScreenSetup;
use super::Workspace;

impl Workspace {
    /// Effective [`ScreenSetup`] for a pane on `machine`: forces OSC 52
    /// clipboard writes off on sandbox VMs and on remote machines before the
    /// daemon's authoritative `MachineList` arrives (M10j host guardrail).
    #[cfg(test)]
    pub(crate) fn screen_setup_for(&self, machine: &crate::model::machines::MachineId) -> ScreenSetup {
        self.restricted_screen_setup(machine, &self.win().screen_setup)
    }

    pub(crate) fn restricted_screen_setup(
        &self,
        machine: &crate::model::machines::MachineId,
        base: &ScreenSetup,
    ) -> ScreenSetup {
        let mut effective = base.clone();
        let unclassified_remote = !self.machines.listed && machine != self.machines.local_id();
        if self.is_sandbox_machine(machine) || unclassified_remote {
            effective.clipboard_writes = false;
        }
        effective
    }

    /// Force OSC 52 clipboard writes off immediately on any sandbox or
    /// unclassified-remote pane, even while its window is still awaiting fonts.
    pub(super) fn restrict_sandbox_clipboard_immediately(&mut self) {
        let ids: Vec<_> = self
            .panes
            .iter()
            .filter(|(_, p)| {
                p.setup.clipboard_writes
                    && (self.is_sandbox_machine(&p.machine)
                        || (!self.machines.listed && &p.machine != self.machines.local_id()))
            })
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(p) = self.panes.get_mut(&id) {
                let mut setup = p.setup.clone();
                setup.clipboard_writes = false;
                p.set_setup(&setup);
            }
        }
    }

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
            self.sync_screens(&self.sizing_owners());
        }
    }

    /// A moved pane may have changed scheme without changing its size.
    pub(super) fn sync_screens(&mut self, owners: &[super::geometry::SizedView]) {
        let mut supplied = std::collections::HashSet::new();
        for owner in owners {
            let Some(name) = self.panes.name_of(owner.pane) else { continue };
            supplied.insert(name);
            self.supply_screen(owner.window, owner.pane, Some(&owner.node));
        }
        if supplied.len() == self.panes.values().count() {
            return;
        }
        // Before measurement or while all copies are hidden, keep answering
        // with the last used window's defaults until a view can size it.
        let retained: Vec<_> = self
            .windows()
            .flat_map(|(window, state)| {
                let tabs = self.layout.tabs_in(window).into_iter().flat_map(|tab| tab.root.panes());
                let blocks = state.block_panes.given().map(|(_, pane, _)| pane);
                tabs.chain(blocks).map(move |pane| (window, pane))
            })
            .collect();
        for &(window, pane) in &retained {
            if self.panes.name_of(pane).is_some_and(|id| !supplied.contains(&id))
                && self.panes.sizes(pane, retained.iter().map(|(_, p)| *p))
            {
                self.supply_screen(window, pane, None);
            }
        }
    }

    fn supply_screen(
        &mut self,
        window: crate::model::layout::WindowId,
        id: PaneId,
        node: Option<&crate::model::blocks::NodeId>,
    ) {
        let Some(machine) = self.panes.get(&id).map(|p| p.machine.clone()) else { return };
        let state = &self.windows[&window];
        if state.layout.awaiting_fonts {
            return;
        }
        let base = node.and_then(|n| state.node_screens.get(n)).unwrap_or(&state.screen_setup).clone();
        let setup = self.restricted_screen_setup(&machine, &base);
        let Some(pane) = self.panes.get_mut(&id) else { return };
        let scheme = |s: &ScreenSetup| s.answers.as_ref().map(|a| a.scheme);
        let changed = scheme(&pane.setup) != scheme(&setup);
        pane.set_setup(&setup);
        if changed && let Some(report) = pane.screen.color_scheme_report() {
            self.report_to(id, report);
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
