//! Clicks and keys in a worktrees tab, Clean up,
//! and what its machine answers. Clean up always asks first, in its
//! dialog; the machine's daemon decides what is removed, and nothing is
//! said to have gone until a list shows it gone.

use super::super::{Effect, Workspace};
use crate::language::messages::{refusals, words};
use crate::language::{Said, Theirs};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::workspace::workers::Worker;
use crate::model::worktrees::batch::Action;
use crate::model::worktrees::clean_up::{Button, CleanUp, WouldLose};
use crate::model::worktrees::rows::{LIST_HEAD, Row};
use crate::model::worktrees::{Hit, NotRemoved, Tabs, WorktreesEffect, WorktreesNotice};
use std::path::Path;
use std::time::Instant;
use yori_client::TerminalId;
use yori_client::worktrees::{Removed, Worktrees};

/// How far a page key scrolls the list, in rows.
const PAGE: isize = 5;

impl Workspace {
    /// Where the terminal `id` of `machine` works, as the branch switcher
    /// names it ("web · studio"); one its machine hasn't listed here yet
    /// by its id.
    pub fn terminal_place(&self, machine: &MachineId, id: &TerminalId) -> Said {
        let session = self.sessions_of(machine).iter().find(|s| s.terminals.iter().any(|t| &t.id == id));
        let name = self.machines.get(machine).map(|m| m.name.as_str()).unwrap_or_default();
        let place = session.map_or_else(|| Theirs::id(id.to_string()), |session| Theirs::name(&session.name));
        words::joined(place, Theirs::name(name)).into()
    }

    /// The terminal `id` working in a worktree of `machine`, named in Clean
    /// up's dialog as the branch switcher names it.
    fn worker_named(&self, machine: &MachineId, id: &TerminalId) -> Worker {
        let listed = self.sessions_of(machine).iter().flat_map(|s| s.terminals.iter().map(move |t| (s, t)));
        match listed.into_iter().find(|(_, t)| &t.id == id) {
            Some((session, terminal)) => self.worker_in(machine, session, terminal),
            None => Worker { agent: false, place: self.terminal_place(machine, id) },
        }
    }

    /// The rows of tab `pane`'s list, as built when its list last came.
    pub fn worktrees_rows(&self, pane: PaneId) -> &[Row] {
        let Some(view) = self.worktrees.views.get(&pane) else { return &[] };
        self.worktrees.listings.get(&view.machine).map_or(&[], |l| view.rows(l))
    }

    // ---- Clean up ----

    /// What removing the worktree at `path` of `machine` would lose, from
    /// its list as last read, the terminals working there named. A main
    /// checkout is never offered.
    fn would_lose(&self, machine: &MachineId, path: &Path) -> Result<WouldLose, Said> {
        let name = self.machines.get(machine).map(|m| m.name.as_str()).unwrap_or_default();
        let listing = self.worktrees.listings.get(machine);
        let (_, worktree) = listing
            .and_then(|l| l.find(path))
            .ok_or_else(|| refusals::not_a_worktree(Theirs::path(path.display().to_string()), Theirs::name(name)))?;
        let workers: Vec<Worker> = worktree.terminals.iter().map(|id| self.worker_named(machine, id)).collect();
        Ok(WouldLose::of(worktree, Worker::all_here(&workers)))
    }

    /// Open Clean up's dialog in tab `pane` for the worktree at `path`,
    /// and ask its machine for its list again: the dialog says what would
    /// go from what is listed now, and offers Remove only once a list
    /// asked for from here has come. Not
    /// while another worktree's removal is under way in the tab: its
    /// answer is still to be said.
    pub(super) fn open_clean_up(&mut self, pane: PaneId, path: &Path) -> Result<(), Said> {
        let view = self.worktrees.views.get(&pane).ok_or_else(refusals::worktrees_closed)?;
        let machine = view.machine.clone();
        if view.batch.review.is_some() {
            return Err(refusals::finish_review().into());
        }
        if let Some(removing) = view.clean_up.as_ref().filter(|d| d.is_removing()) {
            return Err(refusals::still_removing(Theirs::name(&removing.lose.name)).into());
        }
        if let Some(why) = self.worktrees_refused(&machine) {
            return Err(why);
        }
        let lose = self.would_lose(&machine, path)?;
        let fresh_from = self.worktrees.listings.get(&machine).map_or(1, |l| l.fresh_from());
        self.ask_worktrees(&machine)?;
        let view = self.worktrees.views.get_mut(&pane).ok_or_else(refusals::worktrees_closed)?;
        view.selected = Some(path.to_path_buf());
        view.clean_up = Some(CleanUp::open(lose, fresh_from));
        view.said = None;
        self.focus(pane);
        Ok(())
    }

    /// The dialog's first button, pressed now: the removal is asked of
    /// the machine, unless it can't be asked, which the dialog then says.
    fn press_remove(&mut self, pane: PaneId) {
        let Some(machine) = self.worktrees.views.get(&pane).map(|v| v.machine.clone()) else { return };
        let unreachable = self.worktrees_refused(&machine);
        let Some(dialog) = self.worktrees.views.get_mut(&pane).and_then(|v| v.clean_up.as_mut()) else { return };
        let Some(removal) = dialog.press(Instant::now()) else { return };
        if let Some(why) = unreachable {
            return dialog.on_answer(Err(NotRemoved::Unanswered(why)), 0);
        }
        let path = dialog.lose.path.clone();
        self.effects.push(Effect::Worktrees(WorktreesEffect::Remove { machine, pane, path, removal }));
    }

    /// Cancel, Escape or a click outside: the dialog closes, unless its
    /// removal is under way (its answer is still to be said).
    fn cancel_clean_up(&mut self, pane: PaneId) {
        let Some(view) = self.worktrees.views.get_mut(&pane) else { return };
        if !view.clean_up.as_ref().is_some_and(CleanUp::is_removing) {
            view.clean_up = None;
        }
    }

    // ---- what the machine answered ----

    /// What came back for the worktrees tabs and rows.
    pub fn on_worktrees(&mut self, notice: WorktreesNotice) {
        match notice {
            WorktreesNotice::Listed { machine, result } => self.on_worktrees_listed(machine, result),
            WorktreesNotice::Measured { machine, list } => {
                if let Some(listing) = self.worktrees.listings.get_mut(&machine) {
                    listing.on_measured(list, Instant::now());
                    for view in self.worktrees.views.values_mut().filter(|v| v.machine == machine) {
                        view.refresh_batch(listing);
                    }
                }
            }
            WorktreesNotice::Removed { machine, pane, path, result } => {
                self.on_worktree_removed(&machine, pane, &path, result)
            }
        }
    }

    /// `machine`'s list came, or why not: each of its tabs takes it, an
    /// open dialog saying again from it what would go.
    fn on_worktrees_listed(&mut self, machine: MachineId, result: Result<Worktrees, Said>) {
        let listed = result.is_ok();
        let again = self.worktrees.listings.entry(machine.clone()).or_default().on_read(result, Instant::now());
        // What each open dialog would lose now, said before the tabs are changed.
        let dialogs = self.worktrees.views.iter().filter(|(_, v)| v.machine == machine && listed);
        let said_again: Vec<(PaneId, WouldLose)> = dialogs
            .filter_map(|(pane, v)| Some((*pane, self.would_lose(&machine, &v.clean_up.as_ref()?.lose.path).ok()?)))
            .collect();
        for (pane, lose) in said_again {
            if let Some(dialog) = self.worktrees.views.get_mut(&pane).and_then(|v| v.clean_up.as_mut()) {
                dialog.say_again(lose);
            }
        }
        let Tabs { listings, views, .. } = &mut self.worktrees;
        if let Some(listing) = listings.get(&machine) {
            for view in views.values_mut().filter(|v| v.machine == machine) {
                view.on_listed(listing, Instant::now());
            }
        }
        self.follow_listed(&machine);
        if again {
            self.effects.push(Effect::Worktrees(WorktreesEffect::List { machine }));
        }
    }

    /// `machine` answered the removal of `path` that tab `pane` asked.
    /// Whatever it answered, its list is asked again, the tab closed
    /// meanwhile or not, so its sidebar row counts right; the dialog waits
    /// for a list from after it before it says or offers anything more
    /// (which, for a removal done, the list in hand may already be).
    fn on_worktree_removed(
        &mut self,
        machine: &MachineId,
        pane: PaneId,
        path: &Path,
        result: Result<Removed, NotRemoved>,
    ) {
        if self.is_batch_answer(machine, pane, path) {
            if let Some(review) = self.worktrees.views.get_mut(&pane).and_then(|v| v.batch.review.as_mut()) {
                review.answer(result);
            }
            return self.next_removal(pane);
        }
        let answered = !matches!(result, Err(NotRemoved::Unanswered(_)));
        let fresh_from = self.worktrees.listings.get(machine).map_or(1, |l| l.fresh_from());
        let dialog = self.worktrees.views.get_mut(&pane).and_then(|v| v.clean_up.as_mut());
        if let Some(dialog) = dialog.filter(|d| d.lose.path == path) {
            dialog.on_answer(result, fresh_from);
        }
        if !answered {
            return;
        }
        if let Err(why) = self.ask_worktrees(machine)
            && let Some(dialog) = self.worktrees.views.get_mut(&pane).and_then(|v| v.clean_up.as_mut())
        {
            return dialog.unlisted(why);
        }
        let Tabs { listings, views, .. } = &mut self.worktrees;
        if let (Some(listing), Some(view)) = (listings.get(machine), views.get_mut(&pane)) {
            view.settle_dialog(listing, Instant::now());
        }
    }

    // ---- clicks, keys and scrolling ----

    /// A click on `hit` in the worktrees tab `pane`.
    pub fn worktrees_click(&mut self, pane: PaneId, hit: Hit) {
        self.focus(pane);
        let result = match hit {
            Hit::Batch(action) => self.batch_click(pane, action),
            _ if self.reviewing(pane) => return,
            Hit::Row(path) | Hit::Branch(path) | Hit::Made(path) | Hit::LastCommit(path) => {
                self.show_worktree(pane, &path)
            }
            Hit::CleanUp(path) => self.open_clean_up(pane, &path),
            within => {
                self.click_within(pane, within);
                Ok(())
            }
        };
        if let Err(why) = result {
            self.say(why);
        }
    }

    /// A click on something of the shown worktree's files or of the
    /// Clean up dialog: nothing of it can be refused.
    fn click_within(&mut self, pane: PaneId, hit: Hit) {
        match hit {
            Hit::Entry { path, folder } => self.tree_click(pane, &path, folder),
            Hit::More(folder) => {
                if let Some(detail) = self.worktrees.views.get_mut(&pane).and_then(|v| v.detail.as_mut()) {
                    detail.show_all(&folder);
                }
            }
            Hit::Remove => self.press_remove(pane),
            Hit::Cancel => self.cancel_clean_up(pane),
            Hit::DeleteBranch => self.toggle_delete_branch(pane),
            Hit::Diff(hit) => self.worktree_diff_click(pane, hit),
            Hit::Batch(_) | Hit::Row(_) | Hit::Branch(_) | Hit::Made(_) | Hit::LastCommit(_) => {}
            Hit::Repository(_) | Hit::CleanUp(_) => {}
            Hit::List | Hit::Tree | Hit::Text | Hit::Dialog => {}
        }
    }

    fn toggle_delete_branch(&mut self, pane: PaneId) {
        if let Some(dialog) = self.worktrees.views.get_mut(&pane).and_then(|v| v.clean_up.as_mut()) {
            dialog.toggle_branch();
        }
    }

    /// A key in the focused worktrees tab, by its chord's name: whether
    /// the tab took it: ↑ and ↓ move between worktrees, Enter shows
    /// the selected one, Delete (or Backspace) opens Clean up for it. While
    /// the dialog is open the keys are its own.
    pub fn worktrees_key(&mut self, key: Option<&str>) -> bool {
        let Some(pane) = self.layout.focused().filter(|p| self.worktrees.views.contains_key(p)) else {
            return false;
        };
        let Some(key) = key else { return true };
        if self.reviewing(pane) {
            self.batch_key(pane, key);
            return true;
        }
        if self.worktrees.views.get(&pane).is_some_and(|v| v.clean_up.is_some()) {
            self.clean_up_key(pane, key);
            return true;
        }
        let selected = self.worktrees.views.get(&pane).and_then(|v| v.selected.clone());
        let result = match (key, selected) {
            ("space", Some(path)) => self.batch_click(pane, Action::Toggle(path)),
            ("enter", Some(path)) => self.show_worktree(pane, &path),
            // The Mac's delete key is Backspace.
            ("delete" | "backspace", Some(path)) => self.open_clean_up(pane, &path),
            _ => self.move_in_worktrees(pane, key),
        };
        if let Err(why) = result {
            self.say(why);
        }
        true
    }

    /// A key while Clean up's dialog is open: Enter presses Remove only
    /// when that is the default, else cancels, as Escape does; while
    /// the dialog is still checking what would go, Enter does nothing,
    /// since which it would be isn't known yet.
    fn clean_up_key(&mut self, pane: PaneId, key: &str) {
        let Some(dialog) = self.worktrees.views.get(&pane).and_then(|v| v.clean_up.as_ref()) else { return };
        match (key, dialog.button(), dialog.remove_is_default()) {
            ("enter", Button::Checking, _) => {}
            ("enter", _, true) => self.press_remove(pane),
            ("enter", _, false) | ("escape", _, _) => self.cancel_clean_up(pane),
            _ => {}
        }
    }

    /// ↑ and ↓ move the selection a worktree, the page keys scroll the
    /// list; any other key does nothing.
    fn move_in_worktrees(&mut self, pane: PaneId, key: &str) -> Result<(), Said> {
        let step = match key {
            "down" => 1,
            "up" => -1,
            "pagedown" | "pageup" => {
                self.scroll_worktrees(pane, if key == "pagedown" { PAGE } else { -PAGE }, Hit::List);
                return Ok(());
            }
            _ => return Ok(()),
        };
        self.step_worktree_selection(pane, step);
        Ok(())
    }

    pub(super) fn step_worktree_selection(&mut self, pane: PaneId, step: isize) {
        // The list's height, under its line of words; none before the
        // window is laid out, when the selected card is put at the top.
        let pane_height = self.pane_rects().iter().find(|(shown, _)| *shown == pane).map(|(_, rect)| rect.h);
        let room = pane_height.map_or(0.0, |height| (height - LIST_HEAD).max(0.0));
        let Tabs { listings, views, .. } = &mut self.worktrees;
        if let Some(view) = views.get_mut(&pane) {
            view.step(listings.get(&view.machine).map_or(&[], |l| view.rows(l)), step, room);
        }
    }

    /// Scroll what `over` names in tab `pane` (its list, its tree, its
    /// diff, or a file's text) by `rows`. Whether it moved.
    pub fn scroll_worktrees(&mut self, pane: PaneId, rows: isize, over: Hit) -> bool {
        if self.reviewing(pane) {
            let height = self.pane_rects().iter().find(|(shown, _)| *shown == pane).map_or(0.0, |(_, rect)| rect.h);
            return self
                .worktrees
                .views
                .get_mut(&pane)
                .and_then(|v| v.batch.review.as_mut())
                .is_some_and(|review| review.scroll_by(rows, height));
        }
        if matches!(over, Hit::Diff(_)) {
            return self.scroll_worktree_diff(pane, rows);
        }
        let listed = self.worktrees_rows(pane).len();
        let Some(view) = self.worktrees.views.get_mut(&pane) else { return false };
        match (over, view.detail.as_mut()) {
            (Hit::List, _) => {
                let next = (view.scroll as isize + rows).clamp(0, listed.saturating_sub(1) as isize) as usize;
                std::mem::replace(&mut view.scroll, next) != next
            }
            (Hit::Tree, Some(detail)) => detail.scroll_tree(rows),
            (Hit::Text, Some(detail)) => detail.text.as_mut().is_some_and(|(_, viewer)| {
                let before = viewer.top;
                viewer.scroll(rows);
                viewer.top != before
            }),
            _ => false,
        }
    }
}
