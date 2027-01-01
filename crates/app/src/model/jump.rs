//! Jump anywhere (⌘K): one list of what the sidebar
//! shows (this machine's sessions, and their terminals where a session
//! has several), the open tabs, the snippets, every command with its key,
//! and the themes, searched by name.
//!
//! Matching is by subsequence, with a score of our own: a match at the
//! start of the name, then matches at the starts of its words and in
//! runs, rank first; then what was used most recently; then the list's
//! own order. Everything is bounded, so a keystroke costs the same
//! however many sessions there are: at most [`MAX_CANDIDATES`] sessions
//! and terminals are searched, each name by its first [`MAX_TITLE`]
//! characters, the query is at most [`MAX_QUERY`] characters, and at most
//! [`SHOWN`] ordinary results are kept, some of each group
//! ([`super::jump_order::keep`]).

use super::blocks::NodeId;
use super::jump_order::group;
use super::layouts::Copying;
use super::snippets::Targeting;
use crate::language::{Languages, Said, Shown};

mod naming;
mod score;
mod target;

use score::{Work, score};
pub use target::{Forwarding, Target};

/// The longest query, in characters: what's typed after it is dropped.
pub const MAX_QUERY: usize = 200;
/// The most sessions and terminals searched.
pub const MAX_CANDIDATES: usize = 10_000;
/// How much of a name is searched, in characters.
pub const MAX_TITLE: usize = 200;
/// The number of rows in a page of results.
pub const VISIBLE: usize = 9;
/// The most results kept in ordinary search.
pub const SHOWN: usize = 50;
/// How many recently used things are remembered (this run only).
pub const RECENT_KEPT: usize = 32;

/// One thing Jump anywhere can list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// What picking it does.
    pub target: Target,
    /// Its name, which is what's searched.
    pub title: Said,
    /// More about it, quietly: "tab 2", the session a terminal is in; a
    /// snippet's whole command.
    pub detail: Option<Said>,
    /// The key that runs it, for a command that has one.
    pub key: Option<String>,
    /// Where it runs, for a snippet that says more than the focused pane.
    pub runs: Option<Runs>,
}

/// Where a snippet runs, as the snippet itself says: with it, a snippet that
/// comes to run elsewhere is no longer the one that was selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Runs {
    /// As its file has it.
    pub targeting: Targeting,
    /// As its row says it: "Shell · build".
    pub tag: Said,
}

#[cfg(test)]
impl Item {
    /// Its title and its detail in the shipped English, for a test to
    /// compare.
    pub fn in_english(&self) -> (String, String) {
        (self.title.in_english(), self.detail.as_ref().map(Said::in_english).unwrap_or_default())
    }
}

/// Whether a Jump target's rendered content must match byte-for-byte across reloads.
fn is_guarded(target: &Target) -> bool {
    matches!(target, Target::Snippet { .. } | Target::QuickAction { .. })
}

/// An [`Item`] in the words of the language shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    /// What picking it does.
    pub target: Target,
    /// Its name.
    pub title: Shown,
    /// More about it.
    pub detail: Option<Shown>,
    /// The key that runs it.
    pub key: Option<String>,
    /// Where a snippet runs, and how its row says that.
    pub runs: Option<(Targeting, Shown)>,
}

/// A result: which item, its score, and which characters of its title matched.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The item's place in the candidates.
    pub item: usize,
    /// Higher is better.
    pub score: i64,
    /// The matched characters' places in the title: none where its English
    /// or its command's id matched instead.
    pub matched: Vec<usize>,
}

/// An item ready to search.
#[derive(Debug, Clone)]
struct Candidate {
    item: Listed,
    /// Its title, folded to lower case once.
    folded: Vec<char>,
    /// What else finds it where its title isn't the English one: that, and
    /// its command's id. So a command is found without changing the input
    /// method.
    also: Vec<Vec<char>>,
}

impl Candidate {
    fn new(item: Item, languages: &Languages) -> Candidate {
        let title = languages.show(&item.title);
        let english = Languages::english(&item.title);
        let mut also = Vec::new();
        if english != title.text() {
            also.push(fold(&english));
            if let Target::Command(command) = item.target {
                also.push(fold(&command.id()));
            }
        }
        let detail = item.detail.map(|detail| languages.show(&detail));
        let folded = fold(title.text());
        let runs = item.runs.map(|runs| (runs.targeting, languages.show(&runs.tag)));
        Candidate { item: Listed { target: item.target, title, detail, key: item.key, runs }, folded, also }
    }

    /// How well `query` finds it, and where in its title it matched.
    fn score(&self, query: &[char], work: &mut Work) -> Option<(i64, Vec<usize>)> {
        let title = score(query, &self.folded, work);
        let elsewhere = self.also.iter().filter_map(|words| score(query, words, work)).map(|(score, _)| score).max();
        match (title, elsewhere) {
            (Some((title, _)), Some(other)) if other > title => Some((other, Vec::new())),
            (None, Some(other)) => Some((other, Vec::new())),
            (title, _) => title,
        }
    }
}

/// What the search field is for while Jump anywhere is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Search everything.
    Anywhere,
    /// Choose a layout for this window.
    Layouts,
    /// Name a copy of a layout.
    Naming(Copying),
    /// Choose a terminal for this block.
    Terminal(NodeId),
}

/// Jump anywhere while it's open.
#[derive(Debug, Clone)]
pub struct Jump {
    /// Which list is open.
    pub mode: Mode,
    /// First visible result.
    pub top: usize,
    /// What's typed.
    pub query: String,
    /// What an input method is composing into the query (never searched).
    pub marked: Option<String>,
    candidates: Vec<Candidate>,
    /// The best matches, best first. Layouts keep every match.
    pub results: Vec<Found>,
    /// How many items match in all.
    pub count: usize,
    /// Enter cannot pick a selection scrolled away or invalidated by a refresh.
    pub selected: Option<usize>,
    /// Why the last pick didn't run, until the query changes.
    pub message: Option<Said>,
    /// What the last search did (counted only in tests).
    work: Work,
}

impl Jump {
    /// Open on `items` (in the list's own order) in `languages`' words, with
    /// `recent` (most recent first) ranking first while nothing is typed.
    pub fn new(items: Vec<Item>, recent: &[Target], languages: &Languages) -> Jump {
        Self::in_mode(Mode::Anywhere, items, recent, languages)
    }

    /// Open a fresh list in the given mode, with an empty field.
    pub(crate) fn in_mode(mode: Mode, items: Vec<Item>, recent: &[Target], languages: &Languages) -> Jump {
        let mut jump = Jump {
            mode,
            top: 0,
            query: String::new(),
            marked: None,
            candidates: Vec::new(),
            results: Vec::new(),
            count: 0,
            selected: Some(0),
            message: None,
            work: Work::default(),
        };
        jump.set_items(items, recent, languages);
        jump
    }

    /// The list changed (a session came or went): search it again. What
    /// was listed stays where it was, and what's new comes after it, so
    /// nothing moves under the pointer; the selection stays on the same
    /// thing where it's still there, and a refusal's message stays. A
    /// snippet's goes unless it says what it did: Enter never runs what
    /// took its place.
    pub fn set_items(&mut self, items: Vec<Item>, recent: &[Target], languages: &Languages) {
        let kept = self.selected_item().cloned();
        let none_was = self.selected.is_none() && !self.results.is_empty();
        let shown: std::collections::HashMap<_, _> =
            (0..self.results.len()).filter_map(|i| Some((self.result(i)?.target.clone(), i))).collect();
        let before: std::collections::HashMap<Target, usize> =
            self.candidates.iter().enumerate().map(|(i, c)| (c.item.target.clone(), i)).collect();
        let mut items: Vec<(usize, Item)> =
            items.into_iter().map(|item| (before.get(&item.target).copied().unwrap_or(usize::MAX), item)).collect();
        if !before.is_empty() {
            // A stable sort: new items keep their own order, after the rest.
            items.sort_by_key(|(at, _)| *at);
        }
        self.candidates = items.into_iter().map(|(_, item)| Candidate::new(item, languages)).collect();
        let message = self.message.take();
        let top = self.top;
        self.search(recent);
        self.top = top.min(self.results.len().saturating_sub(VISIBLE));
        self.message = message;
        if !shown.is_empty() {
            self.results
                .sort_by_key(|f| shown.get(&self.candidates[f.item].item.target).copied().unwrap_or(usize::MAX));
        }
        let Some(kept) = kept else {
            self.selected = self.selected.filter(|_| !none_was);
            return;
        };
        self.restore_selection(kept);
    }

    fn restore_selection(&mut self, kept: Listed) {
        let at = self.results.iter().position(|f| self.candidates[f.item].item.target == kept.target);
        let guarded = is_guarded(&kept.target);
        self.selected = match (at, guarded) {
            (Some(at), true) => Some(at).filter(|at| self.result(*at) == Some(&kept)),
            (None, _) if matches!(kept.target, Target::Layout(_)) => None,
            (None, true) => None,
            (at, false) => at.or(self.selected),
        };
        self.clear_offscreen_selection();
    }

    /// Select result `i` only when its live item still matches what was drawn.
    /// Guarded items (snippets and quick actions) require the full rendered item
    /// to match so an edited command never runs from a stale click.
    pub fn select_matching(&mut self, i: usize, expected: &Listed) -> bool {
        let matched = self.result(i).is_some_and(|listed| {
            if is_guarded(&expected.target) { listed == expected } else { listed.target == expected.target }
        });
        if matched {
            self.selected = Some(i);
        }
        matched
    }

    /// The item at `i` of the results.
    pub fn result(&self, i: usize) -> Option<&Listed> {
        self.results.get(i).map(|f| &self.candidates[f.item].item)
    }

    /// The item Enter picks.
    pub fn selected_item(&self) -> Option<&Listed> {
        self.result(self.selected?)
    }

    /// The handle of the snippet Enter runs, if it is one.
    pub fn selected_handle(&self) -> Option<&str> {
        match &self.selected_item()?.target {
            Target::Snippet { id, .. } => Some(id),
            _ => None,
        }
    }

    /// The whole command of the snippet Enter runs, if it is one.
    pub fn selected_snippet(&self) -> Option<&str> {
        let item = self.selected_item()?;
        item.detail
            .as_ref()
            .filter(|_| matches!(item.target, Target::Snippet { .. } | Target::QuickAction { snippet: true, .. }))
            .map(Shown::text)
    }

    /// Type `text` at the end of the query (at most [`MAX_QUERY`]
    /// characters in all; control characters are dropped).
    pub fn type_text(&mut self, text: &str, recent: &[Target]) {
        let room = MAX_QUERY.saturating_sub(self.query.chars().count());
        let typed: String = text.chars().filter(|c| !c.is_control()).take(room).collect();
        if typed.is_empty() {
            return;
        }
        self.query.push_str(&typed);
        self.search(recent);
    }

    /// Take the last character of the query back.
    pub fn backspace(&mut self, recent: &[Target]) {
        if self.query.pop().is_some() {
            self.search(recent);
        }
    }

    /// Move by rows, wrapping at either end. With no selection, start
    /// at the corresponding edge of the visible page.
    pub fn step(&mut self, step: isize) {
        let n = self.results.len();
        if n == 0 {
            return;
        }
        let edge = if step > 0 { self.top as isize - 1 } else { (self.top + VISIBLE).min(n) as isize };
        let from = self.selected.map_or(edge, |i| i as isize);
        let selected = (from + step).rem_euclid(n as isize) as usize;
        self.selected = Some(selected);
        self.top = self.top.clamp((selected + 1).saturating_sub(VISIBLE), selected);
    }

    /// Scroll the results without selecting a different command.
    pub fn scroll(&mut self, rows: isize) {
        self.top = self.top.saturating_add_signed(rows).min(self.results.len().saturating_sub(VISIBLE));
        self.clear_offscreen_selection();
    }

    fn clear_offscreen_selection(&mut self) {
        self.selected = self.selected.filter(|i| (self.top..self.top + VISIBLE).contains(i));
    }

    fn search(&mut self, recent: &[Target]) {
        self.top = 0;
        self.message = None;
        self.selected = Some(0);
        let query: Vec<char> = fold(&self.query).into_iter().filter(|c| !c.is_whitespace()).collect();
        let recent = if self.mode == Mode::Layouts { &[][..] } else { recent };
        let rank = |t: &Target| recent.iter().position(|r| r.same_for_recency(t)).unwrap_or(usize::MAX);
        let mut work = Work::default();
        let mut found: Vec<(Found, usize)> = self
            .candidates
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let named = matches!(self.mode, Mode::Naming(_)).then(|| (0, Vec::new()));
                let (score, matched) = named.or_else(|| c.score(&query, &mut work))?;
                Some((Found { item: i, score, matched }, rank(&c.item.target)))
            })
            .collect();
        self.work = work;
        self.count = found.len();
        let candidates = &self.candidates;
        let group_of = |f: &Found| group(&candidates[f.item].item.target);
        super::jump_order::sort(&mut found, !query.is_empty(), group_of);
        if self.mode != Mode::Layouts {
            super::jump_order::keep(&mut found, SHOWN, group_of);
        }
        self.results = found.into_iter().map(|(f, _)| f).collect();
    }
}

/// `text` in lower case, a character for a character (so places in it
/// are places in `text`), at most [`MAX_TITLE`] of them.
fn fold(text: &str) -> Vec<char> {
    text.chars().take(MAX_TITLE).map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}

#[cfg(test)]
mod tests;
