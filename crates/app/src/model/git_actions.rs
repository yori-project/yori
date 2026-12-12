//! What the git menu's actions keep in a changes view:
//! what the sync button says and runs, the last action's outcome with
//! its "Run in a terminal", the small field under the header (a
//! stash's message, a branch's new name), and what is open over
//! the view (the menu, or a picker).
//!
//! The model runs nothing: an action is a `Write::Action` in the view's
//! queue like any other change, and what git said comes back through
//! [`on_done`].

use super::changes::{List, Queued, View};
use super::git_commands::GitCommand;
use super::git_menu::navigation::GitMenu;
use super::git_menu::{self, Entry};
use super::git_picker::Picker;
use yori_client::git::action::Action;
use yori_client::git::branch::{ALREADY_UP_TO_DATE, BranchChange};
use yori_client::git::last_commit::LastCommit;
use yori_client::git::remote::Remote;
use yori_client::git::stash::{Stash, stash_name};
use yori_client::git::{Changes, Write};

/// The most characters the field under the header takes.
pub const FIELD: usize = 200;

/// Something of the git menu's in a changes view's header that can be clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The sync button.
    Sync,
    /// The "⋯" button: opens the git menu.
    Menu,
    /// The field under the header.
    Field,
    /// "Run in a terminal", beside a failure.
    RunInTerminal,
}

/// What the last action said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// It worked.
    pub ok: bool,
    /// What happened, or git's reason.
    pub text: String,
    /// The same git command, for "Run in a terminal": offered on
    /// every failure of a pull, push, publish, fetch or merge.
    pub terminal: Option<Vec<String>>,
}

impl Outcome {
    /// An action refused before git ran, and why.
    pub fn refused(why: String) -> Outcome {
        Outcome { ok: false, text: why, terminal: None }
    }
}

/// What the field under the header is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldPurpose {
    /// A stash's optional message; with `new_files`, `-u`.
    Stash {
        /// Stash new files too.
        new_files: bool,
    },
    /// The new name of the branch checked out.
    Rename,
}

impl FieldPurpose {
    /// What the empty field says.
    pub fn hint(self) -> &'static str {
        match self {
            FieldPurpose::Stash { .. } => "Stash message (optional)",
            FieldPurpose::Rename => "The branch's new name",
        }
    }

    /// How `state` says it.
    pub fn word(self) -> &'static str {
        match self {
            FieldPurpose::Stash { new_files: false } => "stash",
            FieldPurpose::Stash { new_files: true } => "stash-all",
            FieldPurpose::Rename => "rename",
        }
    }
}

/// The small field under the header, while it has the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// What Enter does with its text.
    pub purpose: FieldPurpose,
    /// What's typed.
    pub text: String,
}

impl Field {
    /// Type `text` at its end.
    pub fn type_text(&mut self, text: &str) {
        let room = FIELD.saturating_sub(self.text.chars().count());
        self.text.extend(text.chars().filter(|c| !c.is_control()).take(room));
    }

    /// The action Enter runs, or why the text can't be used.
    pub fn action(&self) -> Result<Action, String> {
        let text = self.text.trim();
        match self.purpose {
            FieldPurpose::Stash { new_files } => {
                let message = (!text.is_empty()).then(|| text.to_string());
                Ok(Action::Stash(Stash::Save { message, new_files }))
            }
            FieldPurpose::Rename => match yori_client::git::changes::bad_branch_name(text) {
                Some(why) => Err(why),
                None => Ok(Action::Branch(BranchChange::Rename(text.to_string()))),
            },
        }
    }
}

/// What is open over a changes view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Over {
    /// The git menu.
    Menu(GitMenu),
    /// A picker: a stash, a branch or a remote.
    Picker(Picker),
}

/// The git menu's side of one changes view.
#[derive(Debug, Clone, Default)]
pub struct Actions {
    /// What the last action said.
    pub outcome: Option<Outcome>,
    /// The field under the header, while it's open.
    pub field: Option<Field>,
    /// The menu or picker open over the view.
    pub over: Option<Over>,
    /// The pull running is the sync button's, and a push follows it if it
    /// works (a push never follows a failed pull).
    pub push_follows: bool,
    /// A command asked before the view's first read, run once it has read.
    pub after_read: Option<(GitCommand, Vec<String>)>,
}

/// Why a file of `list` has no hunk to stage: only the staged and the
/// not-staged lists do.
pub fn no_hunks_of(list: List) -> &'static str {
    match list {
        List::Conflicts => "a conflict is resolved whole: tick its file",
        _ => "committed changes can't be staged",
    }
}

/// What a file of `list` with no hunks and nothing else to say shows in
/// place of its lines.
pub fn no_lines_note(list: List) -> &'static str {
    match list {
        List::Conflicts => "conflict: its lines are as this branch has them",
        _ => "no changes to its lines (its mode changed)",
    }
}

/// Whether `write` may join `view`'s queue: a commit waits until every
/// conflict is resolved, refused as the commit button says it.
pub fn may_queue(view: &View, write: &Write) -> Result<(), String> {
    match write {
        Write::Commit(_) if !view.files(List::Conflicts).is_empty() => Err(view.commit_label()),
        _ => Ok(()),
    }
}

/// One step of the sync button's click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncStep {
    /// `git pull --ff-only`.
    Pull,
    /// `git push`.
    Push,
    /// `git fetch`.
    Fetch,
    /// `git push -u`.
    Publish,
}

impl SyncStep {
    /// The menu's row that does the same: what dims one dims the other.
    fn entry(self) -> Entry {
        match self {
            SyncStep::Pull => Entry::Pull,
            SyncStep::Push => Entry::Push,
            SyncStep::Fetch => Entry::Fetch,
            SyncStep::Publish => Entry::Publish,
        }
    }

    /// How `state` says it.
    pub fn word(self) -> &'static str {
        match self {
            SyncStep::Pull => "pull",
            SyncStep::Push => "push",
            SyncStep::Fetch => "fetch",
            SyncStep::Publish => "publish",
        }
    }
}

/// The sync button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sync {
    /// What it says: "↓3 ↑2", "Publish branch", or "Pulling…" while it runs.
    pub label: String,
    /// What a click runs, in order.
    pub steps: Vec<SyncStep>,
    /// Why a click does nothing now.
    pub reason: Option<String>,
}

/// The sync button of `view`; `None` until the view has read a
/// repository with a branch checked out.
pub fn sync(view: &View) -> Option<Sync> {
    let read = view.read.as_ref()?;
    read.status().branch.as_ref()?;
    if let Some(Queued::Write(Write::Action(Action::Remote(running)))) = &view.writing {
        let reason = Some("git is still running".into());
        return Some(Sync { label: running_label(running).into(), steps: Vec::new(), reason });
    }
    let steps = sync_steps(read);
    let label = match read.status().upstream {
        Some(_) => format!("↓{} ↑{}", read.status().behind, read.status().ahead),
        None => "Publish branch".into(),
    };
    let reason = git_menu::refusal(view, steps[0].entry());
    Some(Sync { label, steps, reason })
}

/// What the sync button says while `running` runs.
fn running_label(running: &Remote) -> &'static str {
    match running {
        Remote::Pull => "Pulling…",
        Remote::Push => "Pushing…",
        Remote::Fetch => "Fetching…",
        Remote::Publish { .. } => "Publishing…",
    }
}

/// Pull when behind, then push when ahead; with neither, fetch, so the
/// counts are fresh; with no upstream, publish.
fn sync_steps(read: &Changes) -> Vec<SyncStep> {
    let st = &read.status();
    if st.upstream.is_none() {
        return vec![SyncStep::Publish];
    }
    match (st.behind > 0, st.ahead > 0) {
        (true, true) => vec![SyncStep::Pull, SyncStep::Push],
        (true, false) => vec![SyncStep::Pull],
        (false, true) => vec![SyncStep::Push],
        (false, false) => vec![SyncStep::Fetch],
    }
}

/// Where Publish branch pushes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublishTo {
    /// `origin`, else the only remote.
    Remote(String),
    /// Several remotes and no `origin`: a picker of them.
    Pick,
}

/// Where `remotes` say Publish branch goes; `None` with no remote at all.
pub fn publish_to(remotes: &[String]) -> Option<PublishTo> {
    match remotes {
        [] => None,
        [only] => Some(PublishTo::Remote(only.clone())),
        many => Some(match many.iter().find(|r| *r == "origin") {
            Some(origin) => PublishTo::Remote(origin.clone()),
            None => PublishTo::Pick,
        }),
    }
}

/// `action` came back in `view`: what it said becomes the outcome, an
/// undone commit's message goes back in the message field, and the
/// sync button's push follows its pull if that worked. Called before
/// the view takes its next change, so the push runs next.
pub fn on_done(view: &mut View, action: &Action, result: &Result<String, String>) {
    let push_follows = std::mem::take(&mut view.actions.push_follows);
    let outcome = match result {
        Ok(said) => {
            match action {
                Action::Remote(Remote::Pull) if push_follows => {
                    view.writes.push_front(Write::Action(Action::Remote(Remote::Push)).into());
                }
                Action::LastCommit(LastCommit::Undo) => view.message = said.clone(),
                Action::LastCommit(LastCommit::Amend(_)) => {
                    view.message.clear();
                    view.editing = false;
                }
                _ => {}
            }
            Outcome { ok: true, text: done_text(action, said), terminal: None }
        }
        Err(why) => Outcome { ok: false, text: why.clone(), terminal: action.terminal_argv() },
    };
    view.actions.outcome = Some(outcome);
}

/// What an action that worked says.
fn done_text(action: &Action, said: &str) -> String {
    match action {
        Action::Remote(remote) => remote_done(remote),
        Action::Stash(stash) => stash_done(stash),
        Action::Branch(change) => branch_done(change, said),
        Action::LastCommit(LastCommit::Amend(_)) => format!("Amended {said}").trim_end().to_string(),
        Action::LastCommit(LastCommit::Undo) => "Undid the last commit: its changes are staged".into(),
    }
}

fn remote_done(remote: &Remote) -> String {
    match remote {
        Remote::Pull => "Pulled".into(),
        Remote::Push => "Pushed".into(),
        Remote::Fetch => "Fetched".into(),
        Remote::Publish { remote, branch } => format!("Published {branch} to {remote}"),
    }
}

fn stash_done(stash: &Stash) -> String {
    match stash {
        Stash::Save { .. } => "Stashed".into(),
        Stash::Apply(n) => format!("Applied {}", stash_name(*n)),
        Stash::Pop(n) => format!("Popped {}", stash_name(*n)),
        Stash::Drop(n) => format!("Dropped {}", stash_name(*n)),
    }
}

fn branch_done(change: &BranchChange, said: &str) -> String {
    match change {
        BranchChange::Merge(name) if said == ALREADY_UP_TO_DATE => format!("Already up to date with {name}"),
        BranchChange::Rename(name) => format!("Renamed to {name}"),
        BranchChange::Delete(name) => format!("Deleted {name}"),
        BranchChange::Merge(name) => format!("Merged {name}"),
    }
}

#[cfg(test)]
mod tests;
