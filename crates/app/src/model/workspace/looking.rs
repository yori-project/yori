//! Where this device's person looks: the pane looked at in
//! each window, and telling the attachments when that changes.

use super::super::layout::PaneId;
use super::Workspace;
use super::effect::Effect;
use std::collections::BTreeSet;

impl Workspace {
    /// The pane this window's person looks at now: the
    /// focused pane of the tab shown, while the window isn't minimised or
    /// hidden, if it shows a terminal it has attached (not the settings, a
    /// viewer, the changes view or Connect a machine).
    pub fn looked_at(&self) -> Option<PaneId> {
        self.looked_at_in(self.layout.current(), self.win().window_shown)
    }

    /// The pane looked at in window `window`, shown or not.
    fn looked_at_in(&self, window: super::super::layout::WindowId, shown: bool) -> Option<PaneId> {
        let pane = self.layout.active_in(window).map(|t| t.stored_focus()).filter(|_| shown)?;
        if !self.placement_of(window)?.draws_panes() {
            return None;
        }
        // Its attachment asked for: before that there's nothing to tell.
        let terminal = self.panes.get(&pane).is_some_and(|p| p.terminal.is_some() && p.attach_sent);
        let other = self.is_own_tab(pane)
            || self.viewers.contains_key(&pane)
            || self.changes.contains_key(&pane)
            || self.history.contains_key(&pane)
            || self.is_worktrees_tab(pane);
        (terminal && !other).then_some(pane)
    }

    /// The panes looked at: each shown
    /// window's tab shown's focused pane.
    pub fn looked_at_all(&self) -> BTreeSet<PaneId> {
        self.windows().filter_map(|(w, v)| self.looked_at_in(w, v.window_shown)).collect()
    }

    /// Tell the attachments where this device's person looks, when it
    /// changed: each pane looked at before that it no longer
    /// is, then each it is now. One being attached (again) is told
    /// afresh, after its `Attach`; one closed needs nothing.
    pub(super) fn tell_looking(&mut self) {
        let now = self.looked_at_all();
        let attaching = |p: PaneId| move |e: &Effect| matches!(e, Effect::Attach { pane, .. } if *pane == p);
        let stale: Vec<PaneId> = self
            .told_looking
            .iter()
            .copied()
            .filter(|t| !self.panes.contains_key(t) || self.effects.iter().any(attaching(*t)))
            .collect();
        for t in stale {
            self.told_looking.remove(&t);
        }
        if now == self.told_looking {
            return;
        }
        for before in self.told_looking.difference(&now).copied().collect::<Vec<_>>() {
            self.effects.push(Effect::LookingAt { pane: before, looking: false });
        }
        for pane in now.difference(&self.told_looking).copied().collect::<Vec<_>>() {
            self.effects.push(Effect::LookingAt { pane, looking: true });
        }
        self.told_looking = now;
    }
}
