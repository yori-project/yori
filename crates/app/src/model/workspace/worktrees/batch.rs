//! Dispatch one non-forced removal at a time between two shared lists.

use super::super::{Effect, Workspace};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::worktrees::batch::{Action, Phase};
use crate::model::worktrees::{Hit, Tabs, WorktreesEffect};
use std::path::Path;

impl Workspace {
    pub(super) fn batch_click(&mut self, pane: PaneId, action: Action) -> Result<(), String> {
        let Tabs { views, listings, .. } = &mut self.worktrees;
        let Some(view) = views.get_mut(&pane) else { return Ok(()) };
        if view.clean_up.is_some() {
            return Ok(());
        }
        if view.batch.review.is_some() {
            self.review_click(pane, action);
            return Ok(());
        }
        let machine = view.machine.clone();
        let Some(listing) = listings.get(&machine) else { return Ok(()) };
        match action {
            Action::All | Action::Ready => {
                view.batch.ready_only = action == Action::Ready;
                view.scroll = 0;
                view.refresh_batch(listing);
            }
            Action::Toggle(path) => view.batch.toggle(listing, path),
            Action::SelectReady => view.batch.checked.clone_from(&listing.ready),
            Action::Clear => view.batch.checked.clear(),
            Action::Review if !view.batch.checked.is_empty() => {
                let from = listing.fresh_from();
                self.ask_worktrees(&machine)?;
                if let Some(view) = self.worktrees.views.get_mut(&pane) {
                    view.said = None;
                    view.batch.open(from);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn review_click(&mut self, pane: PaneId, action: Action) {
        let Some(view) = self.worktrees.views.get_mut(&pane) else { return };
        let Some(review) = &mut view.batch.review else { return };
        match action {
            Action::Close if !review.busy() => {
                if review.phase == Phase::Done {
                    view.batch.checked.clear();
                }
                view.batch.review = None;
            }
            Action::Branches if review.phase == Phase::Review && review.has_branches() => {
                review.delete_branches = !review.delete_branches;
            }
            Action::Confirm if review.phase == Phase::Review => self.next_removal(pane),
            _ => {}
        }
    }

    pub(super) fn reviewing(&self, pane: PaneId) -> bool {
        self.worktrees.views.get(&pane).is_some_and(|v| v.batch.review.is_some())
    }

    pub(super) fn batch_key(&mut self, pane: PaneId, key: &str) {
        match key {
            "escape" => self.review_click(pane, Action::Close),
            "up" | "down" | "pageup" | "pagedown" => {
                let step = match key {
                    "up" => -1,
                    "down" => 1,
                    "pageup" => -5,
                    _ => 5,
                };
                self.scroll_worktrees(pane, step, Hit::Batch(Action::Scroll));
            }
            _ => {}
        }
    }

    pub(super) fn is_batch_answer(&self, machine: &MachineId, pane: PaneId, path: &Path) -> bool {
        self.worktrees
            .views
            .get(&pane)
            .filter(|v| &v.machine == machine)
            .and_then(|v| v.batch.review.as_ref()?.current())
            == Some(path)
    }

    pub(super) fn next_removal(&mut self, pane: PaneId) {
        let Some(machine) = self.worktrees.views.get(&pane).map(|v| v.machine.clone()) else { return };
        let refused = self.worktrees_refused(&machine);
        let Tabs { views, listings, .. } = &mut self.worktrees;
        let Some(review) = views.get_mut(&pane).and_then(|v| v.batch.review.as_mut()) else { return };
        let Some(listing) = listings.get(&machine) else { return review.unverified("List unavailable") };
        if let Some(why) = refused.or_else(|| listing.problem.clone()) {
            return review.unverified(&why);
        }
        if let Some((path, removal)) = review.advance(listing) {
            self.effects.push(Effect::Worktrees(WorktreesEffect::Remove { machine, pane, path, removal }));
        } else if let Err(why) = self.ask_worktrees(&machine)
            && let Some(review) = self.worktrees.views.get_mut(&pane).and_then(|v| v.batch.review.as_mut())
        {
            review.unverified(&why);
        }
    }
}
