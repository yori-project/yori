//! Jump anywhere (⌘K): one list of what the sidebar
//! shows (this machine's sessions, and their terminals where a session
//! has several), the open tabs, every command with its key, and the
//! themes, searched by name.
//!
//! Matching is by subsequence, with a score of our own: a match at the
//! start of the name, then matches at the starts of its words and in
//! runs, rank first; then what was used most recently; then the list's
//! own order. Everything is bounded, so a keystroke costs the same
//! however many sessions there are: at most [`MAX_CANDIDATES`] sessions
//! and terminals are searched, each name by its first [`MAX_TITLE`]
//! characters, the query is at most [`MAX_QUERY`] characters, and at most
//! [`SHOWN`] results are kept.

use super::commands::Command;
use super::jump_order::group;
use super::layout::TabId;
use crate::language::{Languages, Said, Shown};

mod score;

use score::{Work, score};

/// The longest query, in characters: what's typed after it is dropped.
pub const MAX_QUERY: usize = 200;
/// The most sessions and terminals searched.
pub const MAX_CANDIDATES: usize = 10_000;
/// How much of a name is searched, in characters.
pub const MAX_TITLE: usize = 200;
/// The most results kept (and listed).
pub const SHOWN: usize = 50;
/// How many recently used things are remembered (this run only).
pub const RECENT_KEPT: usize = 32;

/// What picking an item does.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// Show this tab.
    Tab(TabId),
    /// Go to this session's tab, or open it (`session.open`).
    Session {
        /// Its machine's id.
        machine: String,
        /// The session's id.
        session: String,
    },
    /// Go to the pane showing this terminal, or open its session.
    Terminal {
        /// Its machine's id.
        machine: String,
        /// Its session.
        session: String,
        /// The terminal.
        terminal: String,
    },
    /// Show this machine in the sidebar (opening it from the rail).
    Machine(String),
    /// Show this pin's files, and the pin in the sidebar.
    Pin {
        /// Its machine's id.
        machine: String,
        /// The pin.
        pin: yori_client::PinId,
    },
    /// Run this command.
    Command(Command),
    /// Switch to this theme (`theme.switch`): `dark`, `light`, `system` or a file's name.
    Theme(String),
    /// Open the SSH address card for this machine (`machine.set-ssh`).
    SshAddress(String),
    /// Hand the focused pane over to this person (`drive.hand-over`).
    HandOver(String),
    /// Move the tab shown to this window (`tab.to-window`).
    ToWindow(String),
    /// Forward a port of a machine, or stop forwarding one (`forward.open`,
    /// `forward.stop`).
    Forward(Forwarding),
    /// Open the installed extension from this repository (`extensions.open`).
    Extension(String),
}

/// What a Jump anywhere item does with a machine's ports.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Forwarding {
    /// Its card takes a port to forward (`forward.open <machine>`).
    Open {
        /// The machine's id.
        machine: String,
    },
    /// Stop forwarding `port` (`forward.stop <machine> <port>`).
    Stop {
        /// The machine's id.
        machine: String,
        /// The port on it.
        port: u16,
    },
}

impl Forwarding {
    /// Its id, as `state` says it: the machine's id, and the port after
    /// it for a stop (`<id>:3000`).
    fn id(&self) -> String {
        match self {
            Forwarding::Open { machine } => machine.clone(),
            Forwarding::Stop { machine, port } => format!("{machine}:{port}"),
        }
    }

    /// The command it runs, with its arguments.
    fn command(&self) -> (Command, Vec<String>) {
        match self {
            Forwarding::Open { machine } => (Command::ForwardOpen, vec![machine.clone()]),
            Forwarding::Stop { machine, port } => (Command::ForwardStop, vec![machine.clone(), port.to_string()]),
        }
    }
}

impl Target {
    /// What kind of thing it is, as `state` says it.
    pub fn kind(&self) -> &'static str {
        match self {
            Target::Tab(_) => "tab",
            Target::Session { .. } => "session",
            Target::Machine(_) => "machine",
            Target::Pin { .. } => "pin",
            Target::Terminal { .. } => "terminal",
            Target::Command(_) => "command",
            Target::Theme(_) => "theme",
            Target::SshAddress(_) => "ssh",
            Target::HandOver(_) => "hand-over",
            Target::ToWindow(_) => "to-window",
            Target::Forward(_) => "forward",
            Target::Extension(_) => "extension",
        }
    }

    /// Its id, as `state` says it.
    pub fn id(&self) -> String {
        match self {
            Target::Tab(t) => t.to_string(),
            Target::Session { session, .. } => session.clone(),
            Target::Machine(m) => m.clone(),
            Target::Pin { pin, .. } => pin.to_string(),
            Target::Terminal { terminal, .. } => terminal.clone(),
            Target::Command(c) => c.id(),
            Target::Theme(t) => t.clone(),
            Target::SshAddress(m) => m.clone(),
            Target::HandOver(who) => who.clone(),
            Target::ToWindow(w) => w.clone(),
            Target::Forward(f) => f.id(),
            Target::Extension(repository) => repository.clone(),
        }
    }

    /// The command picking it runs, with its arguments, for a target that
    /// is a command with arguments: a session opened, an SSH address card,
    /// a hand-over, a tab moved to a window, a port forwarded or stopped, an
    /// extension opened.
    pub fn as_command(&self) -> Option<(Command, Vec<String>)> {
        match self {
            Target::Session { machine, session } => {
                Some((Command::OpenSession, vec![session.clone(), machine.clone()]))
            }
            Target::SshAddress(machine) => Some((Command::SetSsh, vec![machine.clone()])),
            Target::HandOver(who) => Some((Command::HandOver, vec![who.clone()])),
            Target::ToWindow(window) => Some((Command::TabToWindow, vec![window.clone()])),
            Target::Forward(f) => Some(f.command()),
            Target::Extension(repository) => Some((Command::Extensions, vec![repository.clone()])),
            _ => None,
        }
    }
}

/// One thing Jump anywhere can list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// What picking it does.
    pub target: Target,
    /// Its name, which is what's searched.
    pub title: Said,
    /// More about it, quietly: "tab 2", the session a terminal is in.
    pub detail: Option<Said>,
    /// The key that runs it, for a command that has one.
    pub key: Option<String>,
}

#[cfg(test)]
impl Item {
    /// Its title and its detail in the shipped English, for a test to
    /// compare.
    pub fn in_english(&self) -> (String, String) {
        (self.title.in_english(), self.detail.as_ref().map(Said::in_english).unwrap_or_default())
    }
}

/// An [`Item`] in the words of the language shown.
#[derive(Debug, Clone)]
pub struct Listed {
    /// What picking it does.
    pub target: Target,
    /// Its name.
    pub title: Shown,
    /// More about it.
    pub detail: Option<Shown>,
    /// The key that runs it.
    pub key: Option<String>,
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
        Candidate { item: Listed { target: item.target, title, detail, key: item.key }, folded, also }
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

/// Jump anywhere while it's open.
#[derive(Debug, Clone)]
pub struct Jump {
    /// What's typed.
    pub query: String,
    /// What an input method is composing into the query (never searched).
    pub marked: Option<String>,
    candidates: Vec<Candidate>,
    /// The best matches, best first, at most [`SHOWN`].
    pub results: Vec<Found>,
    /// How many items match in all.
    pub count: usize,
    /// The result picked by Enter.
    pub selected: usize,
    /// Why the last pick didn't run, until the query changes.
    pub message: Option<Said>,
    /// What the last search did (counted only in tests).
    work: Work,
}

impl Jump {
    /// Open on `items` (in the list's own order) in `languages`' words, with
    /// `recent` (most recent first) ranking first while nothing is typed.
    pub fn new(items: Vec<Item>, recent: &[Target], languages: &Languages) -> Jump {
        let mut jump = Jump {
            query: String::new(),
            marked: None,
            candidates: Vec::new(),
            results: Vec::new(),
            count: 0,
            selected: 0,
            message: None,
            work: Work::default(),
        };
        jump.set_items(items, recent, languages);
        jump
    }

    /// The list changed (a session came or went): search it again. What
    /// was listed stays where it was, and what's new comes after it, so
    /// nothing moves under the pointer; the selection stays on the same
    /// thing where it's still there, and a refusal's message stays.
    pub fn set_items(&mut self, items: Vec<Item>, recent: &[Target], languages: &Languages) {
        let kept = self.selected_item().map(|i| i.target.clone());
        let shown: Vec<Target> =
            (0..self.results.len()).filter_map(|i| self.result(i)).map(|i| i.target.clone()).collect();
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
        self.search(recent);
        self.message = message;
        if !shown.is_empty() {
            let place = |f: &Found| shown.iter().position(|t| *t == self.candidates[f.item].item.target);
            let mut results = std::mem::take(&mut self.results);
            results.sort_by_key(|f| place(f).unwrap_or(usize::MAX));
            self.results = results;
        }
        if let Some(kept) = kept
            && let Some(at) = self.results.iter().position(|f| self.candidates[f.item].item.target == kept)
        {
            self.selected = at;
        }
    }

    /// The item at `i` of the results.
    pub fn result(&self, i: usize) -> Option<&Listed> {
        self.results.get(i).map(|f| &self.candidates[f.item].item)
    }

    /// The item Enter picks.
    pub fn selected_item(&self) -> Option<&Listed> {
        self.result(self.selected)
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

    /// Move the selection by `step`, wrapping.
    pub fn step(&mut self, step: isize) {
        let n = self.results.len() as isize;
        if n > 0 {
            self.selected = (self.selected as isize + step).rem_euclid(n) as usize;
        }
    }

    fn search(&mut self, recent: &[Target]) {
        self.message = None;
        self.selected = 0;
        let query: Vec<char> = fold(&self.query).into_iter().filter(|c| !c.is_whitespace()).collect();
        let rank = |t: &Target| recent.iter().position(|r| r == t).unwrap_or(usize::MAX);
        let mut work = Work::default();
        let mut found: Vec<(Found, usize)> = self
            .candidates
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let (score, matched) = c.score(&query, &mut work)?;
                Some((Found { item: i, score, matched }, rank(&c.item.target)))
            })
            .collect();
        self.work = work;
        self.count = found.len();
        let candidates = &self.candidates;
        super::jump_order::sort(&mut found, !query.is_empty(), |f| group(&candidates[f.item].item.target));
        found.truncate(SHOWN);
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
