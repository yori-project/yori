//! A session's history tab: what one
//! session's machine recorded of it, as that machine's daemon tells it
//! (`yori_client::history`), newest first, grouped by day. The tab reads
//! the newest [`PAGE`] entries, then the next [`PAGE`] each time "Show
//! earlier" is asked for; new entries come as they happen (the client's
//! `history_news`), never polled, and after a reconnect the newest are read
//! again. Every entry is the daemon's, worded by `yori_client::history::words`
//! as `yori history` words it (D27): nothing here works out what happened.

use super::layout::TabId;
use super::machines::{MachineId, Place};
use std::collections::BTreeMap;
use yori_client::history::words;
use yori_client::{Fingerprint, Happened, HistoryEntry, HistoryNews, HistoryPage, Person, SessionId};

/// How many entries a read asks for: the newest, then each "Show earlier".
pub const PAGE: u32 = 200;

/// The most avatars a line shows (the person who did it first).
pub const PEOPLE: usize = 3;

/// What the history tab asks of a machine's client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryEffect {
    /// Hear `machine`'s history news from now on: begun again, if it was
    /// heard already (its client came back as another).
    Hear {
        /// The machine.
        machine: MachineId,
    },
    /// Hear `machine`'s news no more: no history tab of it is open.
    Unhear {
        /// The machine.
        machine: MachineId,
    },
    /// Read up to [`PAGE`] entries of `session`'s history before entry
    /// `before` (the newest, with none): the answer comes back with `ask`.
    Read {
        /// The tab's pane.
        pane: super::layout::PaneId,
        /// Which read of that tab this is.
        ask: u64,
        /// The machine.
        machine: MachineId,
        /// The session.
        session: SessionId,
        /// Older than this entry's number.
        before: Option<u64>,
    },
}

/// Why a read gave no entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// The machine's daemon keeps no session history (before protocol 22).
    Older,
    /// Refused, or it couldn't be asked: the daemon's (or the client's) words.
    Said(String),
}

/// What came back for a history tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryNotice {
    /// A read's answer.
    Read {
        /// The tab's pane.
        pane: super::layout::PaneId,
        /// Which read.
        ask: u64,
        /// What it gave.
        result: Result<HistoryPage, Unread>,
    },
    /// News of `machine`'s session histories.
    News {
        /// The machine.
        machine: MachineId,
        /// The news.
        news: HistoryNews,
    },
}

/// Which read is under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// The newest [`PAGE`].
    Newest,
    /// The [`PAGE`] before the oldest shown.
    Earlier,
}

/// One row of the tab, newest first, as it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    /// A day's heading: "Wednesday 11 November 2026".
    Day(String),
    /// An entry, by its place in [`View::newest_first`].
    Entry(usize),
    /// "Earlier history was dropped (1,000 entries)": the oldest entry
    /// left, a quiet note at the bottom.
    Dropped(usize),
}

/// One person as a line draws them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    /// Their name on the session's machine.
    pub name: String,
    /// Their initials: one letter, two where two people of the tab would
    /// show the same.
    pub initials: String,
    /// Their key (the machine's own socket: the machine's).
    pub key: Option<Fingerprint>,
}

/// One entry as it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The entry.
    pub entry: HistoryEntry,
    /// Its day's heading.
    pub day: String,
    /// "14:02".
    pub time: String,
    /// What happened, in the words `yori history` prints.
    pub text: String,
    /// Whose avatars it shows, the one who did it first; at most [`PEOPLE`].
    pub people: Vec<Face>,
    /// Its Resume button, if it has one: the workspace's
    /// to say ([`View::lines`] leaves it out).
    pub resume: Option<super::resume::Resume>,
}

/// One history tab: a session's, on its machine.
#[derive(Debug, Clone)]
pub struct View {
    /// The session's machine.
    pub machine: MachineId,
    /// Its name, as the sidebar says it.
    pub machine_name: String,
    /// The session.
    pub session: SessionId,
    /// Its name when the tab opened (the tab follows the listing's).
    pub session_name: String,
    /// The tab.
    pub tab: TabId,
    /// The session's group in the strip.
    pub place: Place,
    /// The entries read and heard, by number.
    entries: BTreeMap<u64, HistoryEntry>,
    /// Older ones are kept than the oldest shown.
    pub more: bool,
    /// The newest have been read at least once.
    pub read: bool,
    /// The read under way, and its ask.
    reading: Option<(u64, Reading)>,
    /// The last ask's number.
    asks: u64,
    /// Why nothing (more) could be read, if something stopped it.
    pub unread: Option<Unread>,
    /// Why its machine refused the last Resume, in its
    /// words: said until the tab next reads its entries, or resumes again.
    pub refused: Option<String>,
    /// The first row shown (the wheel and the keys move it).
    pub scroll: usize,
}

impl View {
    /// A tab of `session` on `machine`, nothing read yet.
    pub fn new(machine: MachineId, machine_name: String, session: SessionId, session_name: String, tab: TabId) -> View {
        let place = Place::new(machine.clone(), session.clone());
        View {
            machine,
            machine_name,
            session,
            session_name,
            tab,
            place,
            entries: BTreeMap::new(),
            more: false,
            read: false,
            reading: None,
            asks: 0,
            unread: None,
            refused: None,
            scroll: 0,
        }
    }

    /// Its tab's title: "api · history".
    pub fn title(&self, name: Option<&str>) -> String {
        format!("{} · history", name.unwrap_or(&self.session_name))
    }

    /// A read is under way.
    pub fn loading(&self) -> bool {
        self.reading.is_some()
    }

    fn ask(&mut self, reading: Reading, pane: super::layout::PaneId) -> HistoryEffect {
        self.asks += 1;
        self.reading = Some((self.asks, reading));
        let before = match reading {
            Reading::Newest => None,
            Reading::Earlier => self.entries.keys().next().copied(),
        };
        HistoryEffect::Read {
            pane,
            ask: self.asks,
            machine: self.machine.clone(),
            session: self.session.clone(),
            before,
        }
    }

    /// Read the newest [`PAGE`] (again): when it opens, and after a
    /// reconnect that may have missed some. One under way is overtaken:
    /// its answer is let go.
    pub fn read_newest(&mut self, pane: super::layout::PaneId) -> HistoryEffect {
        self.ask(Reading::Newest, pane)
    }

    /// "Show earlier": the [`PAGE`] before the oldest shown, unless a read
    /// is under way or none are kept.
    pub fn read_earlier(&mut self, pane: super::layout::PaneId) -> Option<HistoryEffect> {
        if self.reading.is_some() || !self.more || self.entries.is_empty() {
            return None;
        }
        Some(self.ask(Reading::Earlier, pane))
    }

    /// A read's answer: the entries it gave are shown (the newest in place
    /// of the ones shown before them; earlier ones after them).
    pub fn on_read(&mut self, ask: u64, result: Result<HistoryPage, Unread>) {
        let Some((asked, reading)) = self.reading else { return };
        if asked != ask {
            return;
        }
        self.reading = None;
        // What the read says now replaces a refused Resume's words.
        self.refused = None;
        match result {
            Ok(page) => {
                self.unread = None;
                if reading == Reading::Newest {
                    // What came as news after this read stays; everything
                    // older is what the read says now.
                    let newest = page.entries.last().map_or(0, |e| e.number);
                    self.entries.retain(|n, _| *n > newest);
                    self.read = true;
                    self.scroll = 0;
                }
                self.more = page.more;
                for e in page.entries {
                    self.entries.insert(e.number, e);
                }
            }
            Err(why) => self.unread = Some(why),
        }
    }

    /// News of its machine's histories: an entry of its session is shown
    /// at the top (once: one the read gave already is the same entry).
    /// Whether it changed what is shown; [`HistoryNews::ReadAgain`] is the
    /// workspace's to answer.
    pub fn on_entry(&mut self, session: &SessionId, entry: HistoryEntry) -> bool {
        if session != &self.session {
            return false;
        }
        // One shown already, again: a typing entry whose minute is open,
        // its count grown. In its place.
        if let Some(held) = self.entries.get_mut(&entry.number) {
            let changed = *held != entry;
            *held = entry;
            return changed;
        }
        // Shown at the top: rows below it move down, the view stays put
        // while the person reads further down.
        if self.scroll > 0 {
            self.scroll += 1 + usize::from(!self.same_day_as_newest(&entry));
        }
        self.entries.insert(entry.number, entry).is_none()
    }

    fn same_day_as_newest(&self, entry: &HistoryEntry) -> bool {
        self.entries
            .values()
            .next_back()
            .is_some_and(|n| words::Local::of(n.at).date() == words::Local::of(entry.at).date())
    }

    /// The entry numbered `number`, if it is shown.
    pub fn entry(&self, number: u64) -> Option<&HistoryEntry> {
        self.entries.get(&number)
    }

    /// Every entry shown, newest first.
    pub fn newest_first(&self) -> Vec<&HistoryEntry> {
        self.entries.values().rev().collect()
    }

    /// The entries as drawn, newest first: their day, time, words and
    /// people, with each person's initials worked out among everyone the
    /// tab names.
    pub fn lines(&self) -> Vec<Line> {
        let entries = self.newest_first();
        let mut everyone: Vec<(Fingerprint, String)> = Vec::new();
        for e in &entries {
            for p in words::people(&e.what) {
                if let Some(key) = self.key_of(p)
                    && !everyone.iter().any(|(k, _)| *k == key)
                {
                    everyone.push((key, p.name.clone()));
                }
            }
        }
        let initials = super::presence::initials(&everyone);
        entries
            .into_iter()
            .map(|e| {
                let at = words::Local::of(e.at);
                let people = words::people(&e.what)
                    .into_iter()
                    .take(PEOPLE)
                    .map(|p| {
                        let key = self.key_of(p);
                        Face {
                            name: p.name.clone(),
                            initials: key
                                .and_then(|k| initials.get(&k).cloned())
                                .unwrap_or_else(|| super::presence::initial(&p.name)),
                            key,
                        }
                    })
                    .collect();
                let (day, time, text) = (at.day_heading(), at.time(), words::line(&e.what));
                Line { entry: e.clone(), day, time, text, people, resume: None }
            })
            .collect()
    }

    /// The key a person in it is, as presence counts people: theirs, or on
    /// the machine's own socket the machine's.
    pub fn key_of(&self, p: &Person) -> Option<Fingerprint> {
        p.fingerprint.or_else(|| Fingerprint::parse(self.machine.as_str()))
    }

    /// The rows drawn for `lines` (newest first): each day's heading before
    /// its entries, and the dropped entries' note last.
    pub fn rows(lines: &[Line]) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut day: Option<&str> = None;
        for (i, l) in lines.iter().enumerate() {
            if matches!(l.entry.what, Happened::Dropped { .. }) {
                rows.push(Row::Dropped(i));
                continue;
            }
            if day != Some(l.day.as_str()) {
                rows.push(Row::Day(l.day.clone()));
                day = Some(l.day.as_str());
            }
            rows.push(Row::Entry(i));
        }
        rows
    }

    /// What the tab says instead of (or after) its entries, if anything: why
    /// it couldn't read, or that nothing is recorded yet.
    pub fn said(&self) -> Option<String> {
        if let Some(why) = &self.refused {
            return Some(why.clone());
        }
        match &self.unread {
            Some(Unread::Older) => {
                return Some(format!("{}'s yori is older: it keeps no session history", self.machine_name));
            }
            Some(Unread::Said(why)) => return Some(why.clone()),
            None => {}
        }
        (self.read && self.entries.is_empty() && !self.more).then(|| {
            format!(
                "Nothing is recorded in {}'s history yet: who joins, who drives and the terminals that start and end \
                 show here as they happen.",
                self.session_name
            )
        })
    }
}

/// The first letter of `text` a capital, as a note starts.
pub fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests;
