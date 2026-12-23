//! The window's side of the git menu's actions: what
//! each row of the menu, the sync button and each `git.*` command asks
//! git for, queued in its changes view like any other change, and
//! "Run in a terminal". Every action is a git exec on the
//! repository's machine, which its daemon allows an Owner of the machine
//! only; nothing is decided here that git or the daemon doesn't decide
//! again.

use super::{Asked, Prompt, Workspace};
use crate::language::Languages;
use crate::language::Said;
use crate::model::changes::{GitJob, Hit as ViewHit};
use crate::model::commands::Git;
use crate::model::git_actions::{self as actions, Field, FieldPurpose, Hit, Outcome, Over, PublishTo, SyncStep};
use crate::model::git_commands::GitCommand;
use crate::model::git_menu::{self as menu, Entry};
use crate::model::git_picker::{Picker, Purpose};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::run::Run;
use yori_client::git::Write;
use yori_client::git::action::Action;
use yori_client::git::branch::BranchChange;
use yori_client::git::last_commit::LastCommit;
use yori_client::git::remote::Remote;
use yori_client::git::stash::{Stash, stash_name};

impl Workspace {
    // ---- commands ----

    /// What a git menu command does: on the changes view focused; a
    /// `git.*` one asked from a terminal's pane opens its repository's
    /// changes view and runs there once it has read.
    pub(super) fn git_menu_command(&mut self, command: GitCommand, args: &[String]) -> Result<(), Said> {
        let pane = if command.of_the_view() { self.view_pane()? } else { self.action_view()? };
        let view = self.changes.get_mut(&pane).ok_or("that changes view has closed")?;
        if view.read.is_none() && view.problem.is_none() {
            view.actions.after_read = Some((command, args.to_vec()));
            return Ok(());
        }
        self.run_git_command(pane, command, args)
    }

    /// The changes view a `git.*` command acts on: the one focused, else
    /// the focused pane's repository's, opened or gone to.
    fn action_view(&mut self) -> Result<PaneId, Said> {
        self.open_changes()?;
        self.layout.focused().filter(|p| self.changes.contains_key(p)).ok_or_else(|| "there's no changes view".into())
    }

    /// `pane`'s view has read: the command that waited for it runs.
    fn git_after_read(&mut self, pane: PaneId) {
        let Some(view) = self.changes.get_mut(&pane) else { return };
        let Some((command, args)) = view.actions.after_read.take() else { return };
        if view.read.is_none() {
            return;
        }
        if let Err(why) = self.run_git_command(pane, command, &args) {
            self.refuse_action(pane, why);
        }
    }

    fn run_git_command(&mut self, pane: PaneId, command: GitCommand, args: &[String]) -> Result<(), Said> {
        let arg = args.first().map(String::as_str);
        match command {
            GitCommand::Sync => self.sync(pane),
            GitCommand::Menu => self.open_git_menu(pane),
            GitCommand::RenameBranch | GitCommand::DeleteBranch | GitCommand::Merge => {
                self.branch_command(pane, command, arg)
            }
            GitCommand::Pull => self.run_entry(pane, Entry::Pull),
            GitCommand::Push => self.run_entry(pane, Entry::Push),
            GitCommand::Publish => self.run_entry(pane, Entry::Publish),
            GitCommand::Fetch => self.run_entry(pane, Entry::Fetch),
            GitCommand::Amend => self.run_entry(pane, Entry::Amend),
            GitCommand::UndoCommit => self.run_entry(pane, Entry::Undo),
            _ => self.stash_command(pane, command, arg),
        }
    }

    /// `git.rename-branch <name>`, `git.delete-branch [branch]`, `git.merge [branch]`.
    fn branch_command(&mut self, pane: PaneId, command: GitCommand, name: Option<&str>) -> Result<(), Said> {
        let entry = match command {
            GitCommand::RenameBranch => Entry::Rename,
            GitCommand::DeleteBranch => Entry::Delete,
            _ => Entry::Merge,
        };
        let Some(name) = name else { return self.run_entry(pane, entry) };
        self.allowed(pane, entry)?;
        if let Some(why) = yori_client::git::changes::bad_branch_name(name) {
            return Err(why.into());
        }
        let change = match entry {
            Entry::Rename => BranchChange::Rename(name.to_string()),
            Entry::Delete => BranchChange::Delete(name.to_string()),
            _ => BranchChange::Merge(name.to_string()),
        };
        self.queue_action(pane, Action::Branch(change))
    }

    /// `git.stash [message]`, `git.stash-all [message]`, `git.stash-apply
    /// [n]`, `git.stash-pop [n]` (the latest with no `n`), `git.stash-drop
    /// [n]` (picked with no `n`, and asked first either way).
    fn stash_command(&mut self, pane: PaneId, command: GitCommand, arg: Option<&str>) -> Result<(), Said> {
        let message = || arg.map(str::trim).filter(|m| !m.is_empty()).map(str::to_string);
        match command {
            GitCommand::Stash => {
                self.allowed(pane, Entry::Stash)?;
                self.queue_action(pane, Action::Stash(Stash::Save { message: message(), new_files: false }))
            }
            GitCommand::StashAll => {
                self.allowed(pane, Entry::StashAll)?;
                self.queue_action(pane, Action::Stash(Stash::Save { message: message(), new_files: true }))
            }
            GitCommand::StashDrop if arg.is_none() => self.run_entry(pane, Entry::Drop),
            _ => {
                let purpose = match command {
                    GitCommand::StashApply => Purpose::Apply,
                    GitCommand::StashPop => Purpose::Pop,
                    _ => Purpose::Drop,
                };
                self.allowed(pane, Entry::Apply)?;
                self.picked(pane, purpose, arg.unwrap_or("0"))
            }
        }
    }

    // ---- the menu's rows ----

    /// Why `entry` can't run in `pane`'s view now, as its row's tooltip says.
    fn allowed(&self, pane: PaneId, entry: Entry) -> Result<(), Said> {
        let view = self.changes.get(&pane).ok_or("that changes view has closed")?;
        menu::refusal(view, entry).map_or(Ok(()), |why| Err(why.into()))
    }

    /// Run what the menu's row `entry` does in `pane`'s view.
    pub(super) fn run_entry(&mut self, pane: PaneId, entry: Entry) -> Result<(), Said> {
        self.allowed(pane, entry)?;
        match entry {
            Entry::Pull => self.queue_action(pane, Action::Remote(Remote::Pull)),
            Entry::Push => self.queue_action(pane, Action::Remote(Remote::Push)),
            Entry::Fetch => self.queue_action(pane, Action::Remote(Remote::Fetch)),
            Entry::Publish => self.publish(pane),
            e @ (Entry::Commit | Entry::StageAll | Entry::UnstageAll | Entry::Discard) => {
                self.git_command(command_of(e), &[])
            }
            Entry::Switch | Entry::Create => self.open_switcher(Some(pane)),
            Entry::Open(_) => Ok(()),
            _ => self.run_asking_entry(pane, entry),
        }
    }

    /// The rows of the submenus that change the last commit or a stash at
    /// once, or ask first for a name or a message in the field under the
    /// header, or for a pick from a list.
    fn run_asking_entry(&mut self, pane: PaneId, entry: Entry) -> Result<(), Said> {
        match entry {
            Entry::Amend => {
                let message = Some(self.changes[&pane].message.trim().to_string()).filter(|m| !m.is_empty());
                self.queue_action(pane, Action::LastCommit(LastCommit::Amend(message)))
            }
            Entry::Undo => self.queue_action(pane, Action::LastCommit(LastCommit::Undo)),
            Entry::Rename => self.open_field(pane, FieldPurpose::Rename),
            Entry::Stash => self.open_field(pane, FieldPurpose::Stash { new_files: false }),
            Entry::StashAll => self.open_field(pane, FieldPurpose::Stash { new_files: true }),
            Entry::ApplyLatest => self.queue_action(pane, Action::Stash(Stash::Apply(0))),
            Entry::PopLatest => self.queue_action(pane, Action::Stash(Stash::Pop(0))),
            _ => self.open_picker_of(pane, entry),
        }
    }

    /// Open the picker `entry` picks from: the stashes, or the branches
    /// once they are listed.
    fn open_picker_of(&mut self, pane: PaneId, entry: Entry) -> Result<(), Said> {
        let read = self.changes.get(&pane).and_then(|v| v.read.as_ref());
        let stashes = read.map(|r| r.facts().stashes.as_slice()).unwrap_or_default();
        let picker = match entry {
            Entry::Apply => Picker::stashes(Purpose::Apply, stashes),
            Entry::Pop => Picker::stashes(Purpose::Pop, stashes),
            Entry::Drop => Picker::stashes(Purpose::Drop, stashes),
            Entry::Delete => Picker::branches(Purpose::Delete),
            _ => Picker::branches(Purpose::Merge),
        };
        self.open_picker(pane, picker);
        Ok(())
    }

    /// Open the field under the header, the branch's name in it to rename.
    fn open_field(&mut self, pane: PaneId, purpose: FieldPurpose) -> Result<(), Said> {
        let view = self.changes.get_mut(&pane).ok_or("that changes view has closed")?;
        let branch = view.read.as_ref().and_then(|r| r.status().branch.clone());
        let text = branch.filter(|_| purpose == FieldPurpose::Rename).unwrap_or_default();
        view.actions.field = Some(Field { purpose, text });
        view.actions.outcome = None;
        view.editing = false;
        Ok(())
    }

    /// Publish the branch: to `origin`, else the only remote, else
    /// the one picked.
    fn publish(&mut self, pane: PaneId) -> Result<(), Said> {
        let remotes = self.changes[&pane].read.as_ref().map(|r| r.facts().remotes.clone()).unwrap_or_default();
        match actions::publish_to(&remotes) {
            Some(PublishTo::Remote(remote)) => self.publish_to(pane, remote),
            Some(PublishTo::Pick) => {
                self.open_picker(pane, Picker::remotes(&remotes));
                Ok(())
            }
            None => Err("no remote to push to".into()),
        }
    }

    fn publish_to(&mut self, pane: PaneId, remote: String) -> Result<(), Said> {
        let branch = self.changes[&pane].read.as_ref().and_then(|r| r.status().branch.clone());
        let branch = branch.ok_or("no branch is checked out")?;
        self.queue_action(pane, Action::Remote(Remote::Publish { remote, branch }))
    }

    /// What the sync button does: pull when behind, then push when
    /// ahead, a failed pull stopping it; fetch with neither; publish with
    /// no upstream.
    pub(super) fn sync(&mut self, pane: PaneId) -> Result<(), Said> {
        let view = self.changes.get(&pane).ok_or("that changes view has closed")?;
        let sync = actions::sync(view).ok_or("no branch is checked out")?;
        if let Some(why) = sync.reason {
            return Err(why.into());
        }
        let action = match sync.steps[0] {
            SyncStep::Publish => return self.publish(pane),
            SyncStep::Pull => Remote::Pull,
            SyncStep::Push => Remote::Push,
            SyncStep::Fetch => Remote::Fetch,
        };
        self.queue_action(pane, Action::Remote(action))?;
        if let Some(view) = self.changes.get_mut(&pane) {
            view.actions.push_follows = sync.steps[1..] == [SyncStep::Push];
        }
        Ok(())
    }

    /// A picker's row was picked: what it is for runs with its value.
    pub(super) fn picked(&mut self, pane: PaneId, purpose: Purpose, value: &str) -> Result<(), Said> {
        let name = value.to_string();
        let action = match purpose {
            Purpose::Delete => Action::Branch(BranchChange::Delete(name)),
            Purpose::Merge => Action::Branch(BranchChange::Merge(name)),
            Purpose::Publish => return self.publish_to(pane, name),
            Purpose::Apply => Action::Stash(Stash::Apply(self.stash_listed(pane, value)?)),
            Purpose::Pop => Action::Stash(Stash::Pop(self.stash_listed(pane, value)?)),
            Purpose::Drop => return self.ask_drop(pane, self.stash_listed(pane, value)?),
        };
        self.queue_action(pane, action)
    }

    /// The stash `value` numbers, if `pane`'s view lists it.
    fn stash_listed(&self, pane: PaneId, value: &str) -> Result<u32, Said> {
        let n: u32 = value.parse().map_err(|_| "a stash is named by its number, from 0".to_string())?;
        let read = self.changes.get(&pane).and_then(|v| v.read.as_ref());
        match read.is_some_and(|r| r.facts().stashes.iter().any(|s| s.index == n)) {
            true => Ok(n),
            false => Err(format!("there's no {}", stash_name(n)).into()),
        }
    }

    /// Ask before a stash is dropped: it can't be got back here.
    fn ask_drop(&mut self, pane: PaneId, n: u32) -> Result<(), Said> {
        self.win_mut().prompt = Some(Prompt {
            dimmed: None,
            text: format!("Drop {}? It can't be got back here.", stash_name(n)).into(),
            confirm: "Drop stash".into(),
            action: Asked::Git(pane, Action::Stash(Stash::Drop(n))),
            pane: None,
        });
        Ok(())
    }

    /// The question was answered yes: the action runs.
    pub(super) fn run_asked_action(&mut self, pane: PaneId, action: Action) {
        if let Err(why) = self.queue_action(pane, action) {
            self.refuse_action(pane, why);
        }
    }

    /// Queue `action` in `pane`'s view, what the last one said gone.
    pub(super) fn queue_action(&mut self, pane: PaneId, action: Action) -> Result<(), Said> {
        self.queue_write(pane, Write::Action(action))?;
        if let Some(view) = self.changes.get_mut(&pane) {
            view.actions.outcome = None;
        }
        Ok(())
    }

    /// Say under `pane`'s header why an action wasn't run.
    pub(super) fn refuse_action(&mut self, pane: PaneId, why: Said) {
        if let Some(view) = self.changes.get_mut(&pane) {
            view.actions.outcome = Some(Outcome::refused(Languages::english(&why)));
        }
    }

    // ---- the header's clicks ----

    /// A click on `hit` in `pane`'s view, before the view's own clicks:
    /// the field under the header lets go of the keyboard unless the click
    /// is in it, and a click on the sync button, the "⋯" button or "Run in
    /// a terminal" runs, a refusal said under the header. Whether the
    /// click was one of those, and so is done.
    pub(super) fn git_actions_click(&mut self, pane: PaneId, hit: &ViewHit) -> bool {
        if *hit != ViewHit::Actions(Hit::Field)
            && let Some(view) = self.changes.get_mut(&pane)
        {
            view.actions.field = None;
        }
        let ViewHit::Actions(hit) = hit else { return false };
        let result = match hit {
            Hit::Sync => self.sync(pane),
            Hit::Menu => self.open_git_menu(pane),
            Hit::Field => Ok(()),
            Hit::RunInTerminal => self.run_in_terminal(pane),
        };
        if let Err(why) = result {
            self.refuse_action(pane, why);
        }
        true
    }

    /// `pane`'s view has read: what it asks next is asked, and the
    /// command that waited for the read runs.
    pub(super) fn after_read(&mut self, pane: PaneId, machine: &MachineId, next: Option<GitJob>) {
        self.push_jobs(Some(pane), machine, next);
        self.git_after_read(pane);
    }

    /// "Run in a terminal": a new tab in the view's session (the
    /// session of its folder's name, if that one has gone), in the
    /// repository's top folder, running the git command that failed and
    /// then the person's shell, so its outcome and a prompt stay.
    pub fn run_in_terminal(&mut self, pane: PaneId) -> Result<(), Said> {
        let view = self.changes.get(&pane).ok_or("that changes view has closed")?;
        let git = view.actions.outcome.as_ref().and_then(|o| o.terminal.clone());
        let git = git.ok_or("there's nothing to run in a terminal")?;
        let root = view.root().cloned().ok_or("the changes haven't been read yet")?;
        let machine = view.machine.clone();
        let place = view.place.clone().filter(|p| self.place_session(p).is_some());
        let run = Run::Command(then_the_shell(git));
        match place {
            Some(place) => drop(self.new_tab_in(place, Some(root), run)?),
            None => self.new_tab_running_in(&machine, &root, run)?,
        }
        if let Some(view) = self.changes.get_mut(&pane) {
            view.actions.outcome = None;
        }
        Ok(())
    }

    /// What is open over the focused changes view: the git menu, or a picker.
    pub fn git_over(&self) -> Option<(PaneId, &Over)> {
        let pane = self.layout.focused()?;
        self.changes.get(&pane)?.actions.over.as_ref().map(|over| (pane, over))
    }
}

/// `git` (a git command line), then the person's shell, as one command
/// for a new terminal: each word of `git` is passed as it is, never read
/// by a shell.
fn then_the_shell(git: Vec<String>) -> Vec<String> {
    let mut command: Vec<String> =
        ["/bin/sh", "-c", r#""$@"; exec "${SHELL:-/bin/sh}""#, "sh"].map(str::to_string).into();
    command.extend(git);
    command
}

/// The command a git menu row runs as it is: the commit button's commit,
/// Stage all, Unstage all, or the shown file's Discard.
fn command_of(entry: Entry) -> Git {
    match entry {
        Entry::StageAll => Git::StageAll,
        Entry::UnstageAll => Git::UnstageAll,
        Entry::Discard => Git::DiscardFile,
        _ => Git::Commit,
    }
}

#[cfg(test)]
pub(super) mod tests;
