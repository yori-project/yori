//! What a worktrees tab reads for the worktree it shows:
//! its changes since what its daemon compared it with and folded lines' blobs (git,
//! through an exec, as the changes view reads), its tree's listings and
//! an unchanged file's text (the file requests). Each answer finds its
//! way back here by the tab's pane, or by the folder a tree asked for.

use super::super::files::{Read, give_read};
use super::super::{Effect, Workspace};
use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::changes::{GitDone, GitJob, Hit as DiffHit};
use crate::model::files::{Asker, Refusal};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::worktrees::detail::Detail;
use std::path::Path;
use yori_client::files::Listing;

impl Workspace {
    fn list_for_tree(&mut self, pane: PaneId, machine: &MachineId, folders: Vec<String>) {
        if self.removed(machine).is_some() {
            return;
        }
        for path in folders {
            self.effects.push(Effect::ListFolder { machine: machine.clone(), path, asker: Asker::Worktrees(pane) });
        }
    }

    fn git_for_detail(&mut self, pane: PaneId, machine: &MachineId, jobs: impl IntoIterator<Item = GitJob>) {
        if self.removed(machine).is_some() {
            return;
        }
        for job in jobs {
            self.effects.push(Effect::Git { pane: Some(pane), machine: machine.clone(), job });
        }
    }

    /// Show the files of the worktree at `path` in tab `pane`: its
    /// tree from its own folder, and its changes since what its daemon
    /// compared it with.
    pub(super) fn show_worktree(&mut self, pane: PaneId, path: &Path) -> Result<(), Said> {
        let view = self.worktrees.views.get(&pane).ok_or_else(refusals::worktrees_closed)?;
        let machine = view.machine.clone();
        let listing = self.worktrees.listings.get(&machine);
        let (_, worktree) = listing.and_then(|l| l.find(path)).ok_or_else(refusals::worktree_unlisted)?;
        let (mut detail, folders) = Detail::new(&machine, &view.machine_name, worktree, view.tab);
        let read = detail.want_changes();
        let view = self.worktrees.views.get_mut(&pane).ok_or_else(refusals::worktrees_closed)?;
        view.selected = Some(path.to_path_buf());
        view.detail = Some(detail);
        self.list_for_tree(pane, &machine, folders);
        self.git_for_detail(pane, &machine, read);
        Ok(())
    }

    /// Read the shown worktree's changes, open folders and text again
    /// (its tab shown again, the window's focus, after a Clean up).
    pub(super) fn read_detail_again(&mut self, pane: PaneId) {
        let Some(view) = self.worktrees.views.get_mut(&pane) else { return };
        let machine = view.machine.clone();
        let Some(detail) = view.detail.as_mut().filter(|d| !d.gone) else { return };
        let read = detail.want_changes();
        let folders = detail.read_tree_again();
        detail.read_text_again();
        self.git_for_detail(pane, &machine, read);
        self.list_for_tree(pane, &machine, folders);
        self.read_wanted_text(pane);
    }

    /// A list came for `machine`: each of its tabs' shown worktree is
    /// compared with what the list says now, and one whose base changed
    /// has its changes read again.
    pub(super) fn follow_listed(&mut self, machine: &MachineId) {
        let Some(listing) = self.worktrees.listings.get(machine) else { return };
        let mut reads = Vec::new();
        for (pane, view) in self.worktrees.views.iter_mut().filter(|(_, v)| &v.machine == machine) {
            let Some(detail) = view.detail.as_mut() else { continue };
            let Some((_, worktree)) = listing.find(detail.path()) else { continue };
            if detail.follow(worktree) {
                reads.extend(detail.want_changes().map(|job| (*pane, job)));
            }
        }
        for (pane, job) in reads {
            self.git_for_detail(pane, machine, Some(job));
        }
    }

    /// Ask for the text tab `pane` shows, if it wants it and no read of
    /// the tab's is under way: one at a time, so each answer is its own.
    fn read_wanted_text(&mut self, pane: PaneId) {
        let Some(view) = self.worktrees.views.get(&pane) else { return };
        let machine = view.machine.clone();
        if self.removed(&machine).is_some() {
            return;
        }
        let wanted = self.worktrees.views.get_mut(&pane).and_then(|v| v.want_text());
        if let Some(path) = wanted {
            self.effects.push(Effect::ReadFile { machine, pane, path, known: None });
        }
    }

    /// What the diff shown needs read besides its patch, asked for once,
    /// as the changes view's.
    pub(super) fn ask_for_diff_shown(&mut self, pane: PaneId) {
        let Some(view) = self.worktrees.views.get_mut(&pane) else { return };
        let machine = view.machine.clone();
        let Some(detail) = view.detail.as_mut().filter(|d| d.text.is_none()) else { return };
        let jobs = detail.changes.want_for_shown();
        self.git_for_detail(pane, &machine, jobs);
    }

    /// A click on a tree's entry in tab `pane`: a folder opens or closes,
    /// a file shows. A folder that is itself changed (a submodule at
    /// another commit) shows its diff too.
    pub(super) fn tree_click(&mut self, pane: PaneId, path: &str, folder: bool) {
        let Some(view) = self.worktrees.views.get_mut(&pane) else { return };
        let machine = view.machine.clone();
        let Some(detail) = view.detail.as_mut() else { return };
        let folders = if folder { detail.toggle(path) } else { Vec::new() };
        if !folder || detail.marks().contains_key(path) {
            detail.show(path);
        }
        self.read_wanted_text(pane);
        self.list_for_tree(pane, &machine, folders);
    }

    /// Whether `pane` is a worktrees tab.
    pub(in super::super) fn is_worktrees_tab(&self, pane: PaneId) -> bool {
        self.worktrees.views.contains_key(&pane)
    }

    /// What a [`GitJob`] for `pane` (a changes view, a worktrees tab, or
    /// none) found. A worktrees tab's shown worktree reads as a changes
    /// view does, and takes its own answers.
    pub fn on_git_done(
        &mut self,
        pane: Option<PaneId>,
        machine: &MachineId,
        job: GitJob,
        result: Result<GitDone, Said>,
    ) {
        match pane.filter(|p| self.is_worktrees_tab(*p)) {
            Some(pane) => self.on_worktree_git_done(pane, job, result),
            None => self.on_changes_git_done(pane, machine, job, result),
        }
    }

    /// What a [`GitJob`] asked for tab `pane`'s shown worktree found. An
    /// answer for a worktree no longer shown is dropped.
    fn on_worktree_git_done(&mut self, pane: PaneId, job: GitJob, result: Result<GitDone, Said>) {
        let Some(view) = self.worktrees.views.get_mut(&pane) else { return };
        let machine = view.machine.clone();
        let Some(detail) = view.detail.as_mut() else { return };
        match detail.changes.on_diff_done(job, result) {
            Some((GitJob::Changes { folder, .. }, result)) if folder == detail.path() => {
                let (next, folders) = detail.take_changes(result);
                self.git_for_detail(pane, &machine, next);
                self.list_for_tree(pane, &machine, folders);
                // The file shown at once may be one to read as text.
                self.read_wanted_text(pane);
            }
            _ => {}
        }
    }

    /// A listing of `path` on `machine` that tab `pane`'s tree asked for
    /// came: taken by it, if it still shows that tree.
    pub(in super::super) fn on_worktree_listed(
        &mut self,
        pane: PaneId,
        machine: &MachineId,
        path: &str,
        result: Result<Listing, Refusal>,
    ) {
        let detail =
            self.worktrees.views.get_mut(&pane).filter(|v| &v.machine == machine).and_then(|v| v.detail.as_mut());
        let Some(detail) = detail.filter(|d| d.asked(path)) else { return };
        let next = detail.on_listed(path, result);
        self.list_for_tree(pane, machine, next);
    }

    /// A read of a file for `pane` came: taken if a worktrees tab had
    /// asked for it, else handed back.
    pub(in super::super) fn on_worktree_text_read(
        &mut self,
        pane: PaneId,
        result: Result<Read, Said>,
    ) -> Option<Result<Read, Said>> {
        let Some(view) = self.worktrees.views.get_mut(&pane) else { return Some(result) };
        let machine = view.machine.clone();
        let next = view.on_text_read(|viewer| give_read(viewer, result));
        if let Some(path) = next.filter(|_| self.removed(&machine).is_none()) {
            self.effects.push(Effect::ReadFile { machine, pane, path, known: None });
        }
        None
    }

    /// A click on the diff drawn in tab `pane`: its layout, a fold, a big
    /// file's "Show them". Nothing is staged here.
    pub(super) fn worktree_diff_click(&mut self, pane: PaneId, hit: DiffHit) {
        if let DiffHit::Layout(layout) = hit {
            return self.set_diff_layout(layout);
        }
        let Some(view) = self.worktrees.views.get_mut(&pane) else { return };
        let machine = view.machine.clone();
        let job = view.detail.as_mut().and_then(|d| d.changes.diff_click(&hit)).flatten();
        self.git_for_detail(pane, &machine, job);
    }

    /// Scroll the diff drawn in tab `pane` by `rows`. Whether it moved.
    pub(super) fn scroll_worktree_diff(&mut self, pane: PaneId, rows: isize) -> bool {
        let layout = self.diff_layout;
        let detail = self.worktrees.views.get_mut(&pane).and_then(|v| v.detail.as_mut());
        detail.is_some_and(|d| d.changes.scroll_diff(rows, layout))
    }
}
