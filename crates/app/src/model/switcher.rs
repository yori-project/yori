//! The branch switcher: a small list under a pane bar's
//! branch, or the changes view's branch button. The current branch first,
//! then local branches by most recent commit, then remote-only ones,
//! filtered as you type, and "Create branch <typed>" at the end. Picking
//! one switches the repository with `git switch` (never forced), after
//! saying what comes along (`Workspace::switch_branch`).

use super::layout::PaneId;
use super::machines::MachineId;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{changes, refusals};
use std::path::PathBuf;
use yori_client::git::Branches;

/// The most rows the switcher lists at once; the rest are reached by
/// typing (each kind is at most 200, `yori_client::git::changes::BRANCHES`).
pub const ROWS: usize = 12;
/// The most a filter may be.
const FILTER: usize = 200;

/// What a row of the switcher is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// The branch checked out.
    Current,
    /// Another local branch.
    Local,
    /// A remote branch with no local one: switching makes the local
    /// branch that tracks it.
    Remote,
    /// "Create branch <typed>", from `HEAD`.
    Create,
}

/// One row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Its kind.
    pub kind: Kind,
    /// The branch it names (for a remote one, the local name it makes).
    pub name: String,
    /// What it says.
    pub label: Said,
}

/// The switcher, while it's open.
#[derive(Debug, Clone)]
pub struct Switcher {
    /// The repository's machine.
    pub machine: MachineId,
    /// A folder in the repository.
    pub folder: PathBuf,
    /// The pane it was opened from (a terminal's, or a changes view's).
    pub pane: PaneId,
    /// What's typed.
    pub filter: String,
    /// The branches, once listed.
    pub branches: Option<Branches>,
    /// Why they couldn't be listed.
    pub problem: Option<Said>,
    /// The row picked, among [`Switcher::items`].
    pub selected: usize,
}

impl Switcher {
    /// Opened from `pane`, for the repository `folder` is in on `machine`.
    pub fn new(machine: MachineId, folder: PathBuf, pane: PaneId) -> Switcher {
        Switcher { machine, folder, pane, filter: String::new(), branches: None, problem: None, selected: 0 }
    }

    /// Every row, in order, filtered by what's typed (any part of the
    /// name, ignoring case).
    pub fn items(&self) -> Vec<Item> {
        let Some(b) = &self.branches else { return Vec::new() };
        let typed = self.filter.trim();
        let wanted = |name: &str| typed.is_empty() || name.to_lowercase().contains(&typed.to_lowercase());
        let mut out: Vec<Item> = Vec::new();
        let current = b.local.iter().filter(|l| l.current);
        let others = b.local.iter().filter(|l| !l.current);
        for (kind, l) in current.map(|l| (Kind::Current, l)).chain(others.map(|l| (Kind::Local, l))) {
            if wanted(&l.name) {
                out.push(Item { kind, name: l.name.clone(), label: Theirs::name(&l.name).into() });
            }
        }
        for r in &b.remote {
            if wanted(&r.name) {
                let local = r.name.split_once('/').map(|(_, s)| s).unwrap_or(&r.name).to_string();
                out.push(Item { kind: Kind::Remote, name: local, label: Theirs::name(&r.name).into() });
            }
        }
        if !typed.is_empty() && !b.local.iter().any(|l| l.name == typed) {
            out.push(Item {
                kind: Kind::Create,
                name: typed.to_string(),
                label: changes::create_branch(Theirs::name(typed)).into(),
            });
        }
        out
    }

    /// The row picked.
    pub fn picked(&self) -> Option<Item> {
        self.items().into_iter().nth(self.selected)
    }

    /// Type `text` into the filter.
    pub fn type_text(&mut self, text: &str) {
        let room = FILTER.saturating_sub(self.filter.chars().count());
        self.filter.extend(text.chars().filter(|c| !c.is_control()).take(room));
        self.selected = 0;
    }

    /// Take the last character typed back.
    pub fn backspace(&mut self) {
        self.filter.pop();
        self.selected = 0;
    }

    /// Move the pick up (-1) or down (1), staying in the list.
    pub fn step(&mut self, step: isize) {
        let n = self.items().len();
        if n == 0 {
            return;
        }
        self.selected = (self.selected as isize + step).clamp(0, n as isize - 1) as usize;
    }

    /// The branches came back (`None`: not a repository there).
    pub fn on_branches(&mut self, result: Result<Option<Branches>, Said>) {
        match result {
            Ok(Some(b)) => {
                self.branches = Some(b);
                self.problem = None;
            }
            Ok(None) => self.problem = Some(refusals::not_in_repository().into()),
            Err(why) => self.problem = Some(changes::cant_list_branches(why).into()),
        }
        self.selected = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::InEnglish as _;
    use yori_client::git::Branch;

    fn branch(name: &str, current: bool) -> Branch {
        Branch { name: name.into(), upstream: None, when: 0, current }
    }

    #[test]
    fn the_current_branch_comes_first_then_local_then_remote_then_create() {
        let mut s = Switcher::new(MachineId::new("a"), "/r".into(), PaneId(1));
        assert!(s.items().is_empty());
        s.on_branches(Ok(Some(Branches {
            root: "/r".into(),
            local: vec![branch("feature", false), branch("main", true)],
            remote: vec![branch("origin/fix", false)],
            tracked: Vec::new(),
        })));
        let labels: Vec<String> = s.items().into_iter().map(|i| i.label.in_english()).collect();
        assert_eq!(labels, ["main", "feature", "origin/fix"]);
        s.type_text("FI");
        let items = s.items();
        assert_eq!(items.len(), 2);
        assert_eq!((items[0].kind.clone(), items[0].name.as_str()), (Kind::Remote, "fix"), "switching makes fix");
        assert_eq!(items[1].label.in_english(), "Create branch FI");
        s.step(5);
        assert_eq!(s.picked().map(|i| i.kind), Some(Kind::Create));
        s.backspace();
        s.backspace();
        s.type_text("main");
        assert!(s.items().iter().all(|i| i.kind != Kind::Create), "it exists");
        s.on_branches(Ok(None));
        assert_eq!(s.problem.in_english().as_deref(), Some("this folder isn't in a repository"));
    }
}
