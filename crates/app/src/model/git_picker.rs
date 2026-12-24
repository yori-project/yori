//! The git menu's pickers: a stash to apply, pop or drop, a branch to delete or
//! merge, a remote to publish to. Each is a small list in the branch switcher's
//! look, filtered as you type; Enter, or a click on a row, picks it.

use super::switcher::ROWS;
use crate::language::messages::{changes, refusals};
use crate::language::{Message, Said, Theirs};
use yori_client::git::Branches;
use yori_client::git::stash::StashEntry;

/// The most a filter may be.
const FILTER: usize = 200;

/// What a picked row is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Apply the stash picked.
    Apply,
    /// Pop it.
    Pop,
    /// Drop it, asked first.
    Drop,
    /// Delete the local branch picked (`-d`).
    Delete,
    /// Merge the branch picked into the one checked out.
    Merge,
    /// Publish the branch to the remote picked.
    Publish,
}

impl Purpose {
    /// What the empty filter says.
    pub fn hint(self) -> Message {
        match self {
            Purpose::Apply => changes::apply_a_stash(),
            Purpose::Pop => changes::pop_a_stash(),
            Purpose::Drop => changes::drop_a_stash(),
            Purpose::Delete => changes::delete_a_branch(),
            Purpose::Merge => changes::merge_a_branch(),
            Purpose::Publish => changes::publish_to(),
        }
    }

    /// How `state` says it.
    pub fn word(self) -> &'static str {
        match self {
            Purpose::Apply => "stash-apply",
            Purpose::Pop => "stash-pop",
            Purpose::Drop => "stash-drop",
            Purpose::Delete => "delete-branch",
            Purpose::Merge => "merge",
            Purpose::Publish => "publish",
        }
    }
}

/// One row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// What picking it passes on: a stash's number, a branch, a remote.
    pub value: String,
    /// What it says.
    pub label: String,
    /// What it says at the right, muted: a stash's age, "remote".
    pub meta: Option<Said>,
}

/// A picker, while it's open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picker {
    /// What a picked row is for.
    pub purpose: Purpose,
    /// What's typed.
    pub filter: String,
    /// Its rows; `None` while the branches are being listed.
    pub items: Option<Vec<Item>>,
    /// Why they couldn't be listed.
    pub problem: Option<Said>,
    /// The row picked, among [`Picker::shown`].
    pub selected: usize,
}

impl Picker {
    fn with(purpose: Purpose, items: Option<Vec<Item>>) -> Picker {
        Picker { purpose, filter: String::new(), items, problem: None, selected: 0 }
    }

    /// A picker of `stashes`, newest first.
    pub fn stashes(purpose: Purpose, stashes: &[StashEntry]) -> Picker {
        let items = stashes
            .iter()
            .map(|s| Item {
                value: s.index.to_string(),
                label: format!("{}  {}", s.name(), s.subject),
                meta: Some(Theirs::code(&s.age).into()),
            })
            .collect();
        Picker::with(purpose, Some(items))
    }

    /// A picker of the remotes to publish to.
    pub fn remotes(remotes: &[String]) -> Picker {
        let items = remotes.iter().map(|r| Item { value: r.clone(), label: r.clone(), meta: None }).collect();
        Picker::with(Purpose::Publish, Some(items))
    }

    /// A picker of branches, listed once [`Picker::on_branches`] hears them.
    pub fn branches(purpose: Purpose) -> Picker {
        Picker::with(purpose, None)
    }

    /// Whether it waits for the repository's branches.
    pub fn wants_branches(&self) -> bool {
        self.items.is_none() && self.problem.is_none() && matches!(self.purpose, Purpose::Delete | Purpose::Merge)
    }

    /// The branches came back (`None`: not a repository there): every
    /// local branch but the one checked out, and for a merge the remote
    /// ones after them.
    pub fn on_branches(&mut self, result: Result<Option<Branches>, Said>) {
        let b = match result {
            Ok(Some(b)) => b,
            Ok(None) => return self.problem = Some(refusals::not_in_repository().into()),
            Err(why) => return self.problem = Some(changes::cant_list_branches(why).into()),
        };
        let local = b.local.iter().filter(|l| !l.current);
        let mut items: Vec<Item> =
            local.map(|l| Item { value: l.name.clone(), label: l.name.clone(), meta: None }).collect();
        if self.purpose == Purpose::Merge {
            let mut remote: Vec<_> = b.tracked.iter().chain(&b.remote).collect();
            remote.sort_by_key(|r| std::cmp::Reverse(r.when));
            items.extend(remote.into_iter().map(|r| Item {
                value: r.name.clone(),
                label: r.name.clone(),
                meta: Some(changes::remote().into()),
            }));
        }
        self.items = Some(items);
        self.selected = 0;
    }

    /// The rows listed, filtered by what's typed (any part of the label,
    /// ignoring case).
    pub fn shown(&self) -> Vec<&Item> {
        let typed = self.filter.trim().to_lowercase();
        let items = self.items.as_deref().unwrap_or_default();
        items.iter().filter(|i| typed.is_empty() || i.label.to_lowercase().contains(&typed)).collect()
    }

    /// The row picked.
    pub fn picked(&self) -> Option<&Item> {
        self.shown().into_iter().nth(self.selected)
    }

    /// The first row drawn, so the picked one is among the [`ROWS`] in view.
    pub fn first_drawn(&self) -> usize {
        self.selected.saturating_sub(ROWS - 1)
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
        let n = self.shown().len();
        if n == 0 {
            return;
        }
        self.selected = (self.selected as isize + step).clamp(0, n as isize - 1) as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::InEnglish as _;
    use yori_client::git::Branch;

    fn branch(name: &str, when: u64, current: bool) -> Branch {
        Branch { name: name.into(), upstream: None, when, current }
    }

    fn branches() -> Branches {
        Branches {
            root: "/r".into(),
            local: vec![branch("feature", 3, true), branch("main", 2, false), branch("old", 1, false)],
            remote: vec![branch("origin/fix", 5, false)],
            tracked: vec![branch("origin/main", 9, false)],
        }
    }

    #[test]
    fn a_stash_picker_lists_each_stash_with_its_age_and_filters_as_typed() {
        let stashes = [
            StashEntry { index: 0, subject: "On main: half a fix".into(), age: "5 minutes ago".into() },
            StashEntry { index: 1, subject: "WIP on main: 3f2a9c1 tidy".into(), age: "2 hours ago".into() },
        ];
        let mut p = Picker::stashes(Purpose::Pop, &stashes);
        assert!(!p.wants_branches());
        let rows: Vec<(&str, Option<String>)> =
            p.shown().iter().map(|i| (i.label.as_str(), i.meta.clone().in_english())).collect();
        assert_eq!(
            rows,
            [
                ("stash@{0}  On main: half a fix", Some("5 minutes ago".into())),
                ("stash@{1}  WIP on main: 3f2a9c1 tidy", Some("2 hours ago".into())),
            ]
        );
        p.type_text("TIDY\u{1b}");
        assert_eq!(p.filter, "TIDY", "a control character is never typed");
        assert_eq!(p.picked().map(|i| i.value.as_str()), Some("1"), "its number is what is passed on");
        p.backspace();
        p.type_text("x");
        assert!(p.picked().is_none() && p.shown().is_empty());
    }

    #[test]
    fn delete_lists_local_branches_but_the_current_one_and_merge_the_remote_ones_too() {
        let mut delete = Picker::branches(Purpose::Delete);
        assert!(delete.wants_branches() && delete.shown().is_empty());
        delete.on_branches(Ok(Some(branches())));
        let names: Vec<&str> = delete.shown().iter().map(|i| i.value.as_str()).collect();
        assert_eq!(names, ["main", "old"]);
        let mut merge = Picker::branches(Purpose::Merge);
        merge.on_branches(Ok(Some(branches())));
        let rows: Vec<(&str, Option<String>)> =
            merge.shown().iter().map(|i| (i.value.as_str(), i.meta.clone().in_english())).collect();
        assert_eq!(
            rows,
            [
                ("main", None),
                ("old", None),
                ("origin/main", Some("remote".into())),
                ("origin/fix", Some("remote".into()))
            ],
            "the remote ones by most recent commit, one a local branch tracks among them"
        );
        merge.step(9);
        assert_eq!(merge.picked().map(|i| i.value.as_str()), Some("origin/fix"), "the pick stays in the list");
        assert_eq!(merge.first_drawn(), 0);
    }

    #[test]
    fn a_list_that_fails_says_why_and_a_remote_picker_lists_the_remotes() {
        let mut p = Picker::branches(Purpose::Merge);
        p.on_branches(Err("fatal: bad".into()));
        assert_eq!(p.problem.clone().in_english().as_deref(), Some("couldn't list the branches: fatal: bad"));
        assert!(!p.wants_branches(), "not asked again");
        p.on_branches(Ok(None));
        assert_eq!(p.problem.clone().in_english().as_deref(), Some("this folder isn't in a repository"));
        let p = Picker::remotes(&["fork".into(), "upstream".into()]);
        assert_eq!((p.purpose, p.shown().len()), (Purpose::Publish, 2));
        assert_eq!(Purpose::Publish.hint().in_english(), "Publish to a remote");
    }
}
