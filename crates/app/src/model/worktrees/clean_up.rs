//! Clean up's dialog: what removing a worktree would
//! lose, said before anything is asked of its machine, from a list asked
//! for as the dialog opens (Remove waits for it, and every list that
//! comes while it is open says it again); git's refusal, and "Remove
//! anyway" as a second, separate click, offered only once a list asked
//! for after the refusal has said again what would go; and what the
//! removal did, said only once a list its machine's daemon read after the
//! removal ([`yori_client::worktrees::Worktrees::is_after`]) shows the worktree gone.
//!
//! The dialog decides nothing: the daemon refuses a main checkout and
//! anything it doesn't list, and git decides what force removes.

use super::NotRemoved;
use super::rows::{folder_name, head_words};
use crate::language::messages::{words, worktrees};
use crate::language::{Message, Said, Theirs};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use yori_client::worktrees::{BranchOutcome, ComparedWith, Head, Removal, Removed, Worktree};

/// Where the dialog is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// A list is being asked for, so what would go is said as it is now:
    /// on opening, or after the machine refused (in its words), before
    /// Remove anyway is offered. Nothing can be removed meanwhile.
    Checking {
        /// What the machine answered the removal just asked, if it refused.
        refused: Option<Said>,
        /// The list it waits for is one asked for no earlier than this
        /// ([`super::listing::Listing::fresh_from`]).
        fresh_from: u64,
    },
    /// Asking: nothing sent yet.
    Asking,
    /// The removal is asked of the machine, forced or not.
    Removing {
        /// With git's `--force`.
        force: bool,
    },
    /// The machine answered no: Remove anyway is offered.
    Refused {
        /// Its words.
        why: Said,
        /// When Remove anyway starts taking a press: a double-click's
        /// time after it was shown, so the second press of a double-click
        /// on Remove, landing where Remove anyway now is, never forces.
        takes_press_from: Instant,
    },
    /// The machine couldn't be asked, or the list after the removal
    /// couldn't be read, and why: nothing more is known.
    Failed(Said),
    /// Removed, as the machine answered (what became of its branch, and
    /// where the removal comes among its daemon's lists): nothing is said
    /// until a list read after it shows the worktree gone.
    Removed(Removed),
}

/// What a list says removing a worktree would lose: replaced whole by
/// each list that comes while the dialog is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WouldLose {
    /// The worktree's folder, as the list gave it.
    pub path: PathBuf,
    /// Its folder's name.
    pub name: String,
    /// Its branch, if it is on one: what the checkbox names.
    pub branch: Option<String>,
    /// What would go, each a line.
    pub lines: Vec<Said>,
    /// The worktree has nothing to lose: Remove is the default button, and its
    /// branch's box starts ticked.
    pub nothing_to_lose: bool,
}

impl WouldLose {
    /// What removing `worktree` would lose, the terminals
    /// the daemon says work there named by `workers` ("A terminal in web ·
    /// studio works here.").
    pub fn of(worktree: &Worktree, workers: Option<Said>) -> WouldLose {
        let mut lines = would_lose(worktree);
        lines.extend(workers);
        WouldLose {
            path: worktree.path.clone(),
            name: folder_name(&worktree.path),
            branch: match &worktree.head {
                Head::Branch(branch) => Some(branch.clone()),
                Head::Detached(_) => None,
            },
            lines,
            nothing_to_lose: worktree.has_nothing_to_lose(),
        }
    }
}

/// The dialog for one worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanUp {
    /// What the last list says would go.
    pub lose: WouldLose,
    /// "Also delete branch … if merged", once the person ticked or
    /// unticked it: a new list leaves it as they set it.
    branch_choice: Option<bool>,
    /// Where it is.
    pub stage: Stage,
}

/// The dialog's first button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// "Remove".
    Remove,
    /// "Remove anyway": forced, offered only after a refusal.
    RemoveAnyway,
    /// "Removing…": nothing to click while the machine works.
    Removing,
    /// "Checking…": nothing to click until a list has said what would go.
    Checking,
}

impl Button {
    /// Its words.
    pub fn label(self) -> Message {
        match self {
            Button::Remove => words::remove(),
            Button::RemoveAnyway => worktrees::remove_anyway(),
            Button::Removing => words::removing(),
            Button::Checking => worktrees::checking(),
        }
    }
}

impl CleanUp {
    /// The dialog saying `lose`, checking it against a list asked for no
    /// earlier than `fresh_from` before it offers Remove.
    pub fn open(lose: WouldLose, fresh_from: u64) -> CleanUp {
        CleanUp { lose, branch_choice: None, stage: Stage::Checking { refused: None, fresh_from } }
    }

    /// A list came while the dialog is open: what would go, whether there
    /// is nothing to lose (so which button is the default) and its branch
    /// are said again from it.
    pub fn say_again(&mut self, lose: WouldLose) {
        self.lose = lose;
    }

    /// Whether "Also delete branch … if merged" is ticked: as the
    /// person set it, else only for a worktree with nothing to lose.
    pub fn delete_branch(&self) -> bool {
        self.branch_choice.unwrap_or(self.lose.nothing_to_lose)
    }

    /// The list it checks with before it offers anything, if it is
    /// checking: one asked for no earlier than this.
    pub fn checks_from(&self) -> Option<u64> {
        match self.stage {
            Stage::Checking { fresh_from, .. } => Some(fresh_from),
            _ => None,
        }
    }

    /// The list the dialog was checking with came, at `now`: Remove is
    /// offered, or, after a refusal, Remove anyway, which takes a press
    /// only from `double_click` later.
    pub fn checked(&mut self, now: Instant, double_click: Duration) {
        let Stage::Checking { refused, .. } = &self.stage else { return };
        self.stage = match refused {
            Some(why) => Stage::Refused { why: why.clone(), takes_press_from: now + double_click },
            None => Stage::Asking,
        };
    }

    /// The list the dialog waits for couldn't be had, and `why`: it says
    /// so, and offers no force.
    pub fn unlisted(&mut self, why: Said) {
        self.stage = Stage::Failed(worktrees::cant_list_again(why).into());
    }

    /// Tick or untick "Also delete branch … if merged".
    pub fn toggle_branch(&mut self) {
        if self.lose.branch.is_some() && !self.is_removing() {
            self.branch_choice = Some(!self.delete_branch());
        }
    }

    /// "Remove yori-links?".
    pub fn question(&self) -> Message {
        worktrees::remove_question(Theirs::name(&self.lose.name))
    }

    /// The first button as it stands.
    pub fn button(&self) -> Button {
        match self.stage {
            Stage::Asking | Stage::Failed(_) => Button::Remove,
            Stage::Refused { .. } => Button::RemoveAnyway,
            Stage::Removing { .. } | Stage::Removed(_) => Button::Removing,
            Stage::Checking { .. } => Button::Checking,
        }
    }

    /// Whether the first button takes a press at `now`.
    pub fn takes_press(&self, now: Instant) -> bool {
        match self.stage {
            Stage::Asking | Stage::Failed(_) => true,
            Stage::Refused { takes_press_from, .. } => now >= takes_press_from,
            Stage::Removing { .. } | Stage::Removed(_) | Stage::Checking { .. } => false,
        }
    }

    /// Its removal is under way, or done and waiting for the list that
    /// shows it: the dialog stays until that is said.
    pub fn is_removing(&self) -> bool {
        matches!(self.stage, Stage::Removing { .. } | Stage::Removed(_))
    }

    /// Whether Enter presses Remove: only for a worktree with nothing
    /// to lose, and never Remove anyway.
    pub fn remove_is_default(&self) -> bool {
        self.lose.nothing_to_lose && self.stage == Stage::Asking
    }

    /// What the machine said, to show in the dialog.
    pub fn said(&self) -> Option<&Said> {
        match &self.stage {
            Stage::Refused { why, .. } | Stage::Failed(why) | Stage::Checking { refused: Some(why), .. } => Some(why),
            _ => None,
        }
    }

    /// The first button was pressed at `now`: the removal to ask for, if
    /// it has one to ask. Force goes only with Remove anyway, the click
    /// after a refusal, never the first, and never a press that came
    /// before Remove anyway took one.
    pub fn press(&mut self, now: Instant) -> Option<Removal> {
        if !self.takes_press(now) {
            return None;
        }
        let force = self.button() == Button::RemoveAnyway;
        self.stage = Stage::Removing { force };
        Some(Removal { force, delete_branch: self.delete_branch() && self.lose.branch.is_some() })
    }

    /// The machine answered the removal. Removed: the dialog waits for a
    /// list read after it. Refused: it checks again before it offers
    /// anything, with a list asked for no earlier than `fresh_from`.
    pub fn on_answer(&mut self, result: Result<Removed, NotRemoved>, fresh_from: u64) {
        self.stage = match result {
            Ok(removed) => Stage::Removed(removed),
            Err(NotRemoved::Refused(why)) => Stage::Checking { refused: Some(why), fresh_from },
            Err(NotRemoved::Unanswered(why)) => Stage::Failed(why),
        };
    }

    /// "Removed yori-links. Deleted branch feat/links.", once a list shows
    /// it gone.
    pub fn done_words(&self, outcome: &BranchOutcome) -> Message {
        let removed = Theirs::name(&self.lose.name);
        match outcome {
            BranchOutcome::NotAsked => worktrees::done(removed),
            BranchOutcome::Deleted { branch } => worktrees::done_deleted(removed, Theirs::name(branch)),
            BranchOutcome::Kept { branch, reason } => {
                worktrees::done_kept(removed, Theirs::name(branch), Said::AsSent(reason.clone()))
            }
        }
    }
}

/// What removing `worktree` would lose, from the daemon's facts.
fn would_lose(worktree: &Worktree) -> Vec<Said> {
    let Some(facts) = worktree.facts() else { return vec![worktrees::would_lose_unknown().into()] };
    let mut lines: Vec<Said> = Vec::new();
    if facts.uncommitted > 0 {
        lines.push(worktrees::would_lose_changes(facts.uncommitted.into()).into());
    }
    match &facts.compared_with {
        ComparedWith::MergeBase { counts, .. } if counts.ahead == 0 => {}
        ComparedWith::MergeBase { branch, counts, .. } => {
            let (ahead, base) = (counts.ahead.into(), Theirs::name(branch));
            lines.push(match &worktree.head {
                Head::Branch(_) => worktrees::commits_kept(ahead, base).into(),
                Head::Detached(_) => worktrees::commits_unkept(ahead, base, head_words(&worktree.head)).into(),
            });
        }
        ComparedWith::Head | ComparedWith::Nothing => lines.push(worktrees::not_compared().into()),
    }
    lines
}

#[cfg(test)]
mod tests;
