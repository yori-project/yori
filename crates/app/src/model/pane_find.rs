//! Find in a terminal: a pane's find field, what it
//! found in the pane's own screen and history (the client crate's
//! find, over the lines the pane holds; on the alternate screen only what
//! the program shows), the match gone to, and where the view is.
//!
//! Stepping scrolls the pane's view to the match; output is found
//! again as it comes, at most every [`REFIND_EVERY`], and doesn't move a
//! view that is on a match; closing leaves the view where it is. Nothing here
//! reaches the daemon: where each person's view is scrolled is their own.

use super::pane::Pane;
use crate::language::Languages;
use crate::language::messages::files;
use crate::language::{Said, Theirs};
use std::time::{Duration, Instant};
use yori_client::find::{Case, Finder, Match, Query, Syntax, on_line};
use yori_vt::{Screen, Scroll};

/// Output is found again at most this often while find is open: a
/// busy program never has its whole history looked through every frame.
pub const REFIND_EVERY: Duration = Duration::from_millis(200);

/// The most characters the field takes, as the viewer's.
pub const FIELD_MAX_CHARS: usize = 128;

/// A pane's find: what it looks for, kept for the pane's life so that
/// ⌘F opens with it again, and the field while it is open.
#[derive(Debug, Default)]
pub struct PaneFind {
    /// What it looks for.
    pub query: Query,
    /// The field, while open.
    pub field: Option<FindField>,
}

/// The find field open on a pane.
#[derive(Debug)]
pub struct FindField {
    /// Its words are selected (as ⌘F leaves them): what is typed
    /// next replaces them.
    pub selected: bool,
    /// What looking found.
    pub found: Found,
    /// When the pane's screen was last looked at, and at what size.
    looked_at: Instant,
    looked_size: (u16, u16),
    /// Output came since.
    changed: bool,
}

/// What looking for a query found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// Nothing is typed: nothing is looked for.
    Nothing,
    /// No line has it.
    NoMatch,
    /// The matches, oldest line first (the history's lines, then the
    /// screen's), and the one gone to.
    Matches {
        /// Every match, at most the client crate's cap.
        matches: Vec<Match>,
        /// The one gone to, by its index.
        current: usize,
    },
    /// The pattern isn't one: what's wrong with it.
    Broken(String),
}

impl Found {
    /// What the field says beside its words: "3 of 20", "no
    /// matches", what's wrong with a pattern, or nothing.
    pub fn said(&self) -> Option<Said> {
        match self {
            Found::Nothing => None,
            Found::NoMatch => Some(files::no_matches().into()),
            Found::Matches { matches, current } => {
                Some(files::match_of(Theirs::number(current + 1), Theirs::number(matches.len())).into())
            }
            Found::Broken(why) => Some(Theirs::error(why).into()),
        }
    }

    /// The match gone to.
    pub fn current(&self) -> Option<Match> {
        match self {
            Found::Matches { matches, current } => Some(matches[*current]),
            _ => None,
        }
    }
}

/// What looking at a pane's output again did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refind {
    /// Nothing: its find is closed, or nothing came since it looked.
    Idle,
    /// It looked again: what is drawn of it changed.
    Looked,
    /// Output came, and it looks again at this time.
    Due(Instant),
}

/// A match lit in a pane's view: its row of the view, its columns (the
/// first, and one past the last), and whether it is the current one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lit {
    /// The row of the view, from 0 at its top.
    pub row: u16,
    /// Its first column.
    pub from: u16,
    /// One past its last column.
    pub to: u16,
    /// It is the match gone to.
    pub current: bool,
}

impl PaneFind {
    /// Whether the field is open.
    pub fn is_open(&self) -> bool {
        self.field.is_some()
    }

    /// The pane's screen changed (output, a redraw): looked at again
    /// once due.
    pub(super) fn screen_changed(&mut self) {
        if let Some(field) = self.field.as_mut() {
            field.changed = true;
        }
    }
}

impl Pane {
    /// ⌘F: open the field with its words selected (open already,
    /// select them again), and look.
    pub fn open_find(&mut self, now: Instant) {
        let size = self.screen.size();
        let field = self.find.field.get_or_insert(FindField {
            selected: false,
            found: Found::Nothing,
            looked_at: now,
            looked_size: size,
            changed: false,
        });
        field.selected = !self.find.query.text.is_empty();
        self.find_and_show(now);
    }

    /// Escape or close: the field and its lit matches go, and the
    /// view stays where it is.
    pub fn close_find(&mut self) {
        self.find.field = None;
    }

    /// Type `text` into the open field (replacing its words while they
    /// are selected), and look.
    pub fn type_in_find(&mut self, text: &str, now: Instant) {
        let typed: String = text.chars().filter(|c| !c.is_control()).collect();
        let Some(field) = self.find.field.as_mut().filter(|_| !typed.is_empty()) else { return };
        let query = &mut self.find.query.text;
        if std::mem::take(&mut field.selected) {
            query.clear();
        }
        let room = FIELD_MAX_CHARS.saturating_sub(query.chars().count());
        query.extend(typed.chars().take(room));
        self.find_and_show(now);
    }

    /// Backspace in the open field: its last character, or all its words
    /// while they are selected; and look.
    pub fn erase_in_find(&mut self, now: Instant) {
        let Some(field) = self.find.field.as_mut() else { return };
        if std::mem::take(&mut field.selected) {
            self.find.query.text.clear();
        } else {
            self.find.query.text.pop();
        }
        self.find_and_show(now);
    }

    /// Match case on or off, and look.
    pub fn toggle_find_case(&mut self, now: Instant) {
        let query = &mut self.find.query;
        query.case = if query.case == Case::Ignored { Case::Matched } else { Case::Ignored };
        self.find_and_show(now);
    }

    /// Regex on or off, and look.
    pub fn toggle_find_regex(&mut self, now: Instant) {
        let query = &mut self.find.query;
        query.syntax = if query.syntax == Syntax::Text { Syntax::Regex } else { Syntax::Text };
        self.find_and_show(now);
    }

    /// Go `step` matches on (`-1`: back), wrapping, and scroll the view
    /// to it.
    pub fn step_find(&mut self, step: isize) {
        let Some(field) = self.find.field.as_mut() else { return };
        field.selected = false;
        if let Found::Matches { matches, current } = &mut field.found {
            *current = (*current as isize + step).rem_euclid(matches.len() as isize) as usize;
        }
        self.show_current_match();
    }

    /// Look again if output came (or the screen's size changed) since the
    /// last look and [`REFIND_EVERY`] has passed, keeping the match
    /// gone to and the view as they are.
    pub fn refind_if_due(&mut self, now: Instant) -> Refind {
        let Some(field) = self.find.field.as_ref() else { return Refind::Idle };
        if !field.changed && field.looked_size == self.screen.size() {
            return Refind::Idle;
        }
        let due = field.looked_at + REFIND_EVERY;
        if now < due {
            return Refind::Due(due);
        }
        self.look(now);
        Refind::Looked
    }

    /// Feed the program's output to the screen. While find has a match
    /// gone to, a view following the output is held where it was, so it
    /// stays on that match.
    pub(super) fn feed_finding(&mut self, bytes: &[u8]) {
        self.find.screen_changed();
        let hold =
            self.find.field.as_ref().and_then(|f| f.found.current()).is_some() && self.screen.viewport_at_bottom();
        let before = self.screen.scrollbar().total;
        self.screen.feed(bytes);
        let grew = self.screen.scrollbar().total.saturating_sub(before);
        if hold && grew > 0 {
            self.screen.scroll_viewport(Scroll::Rows(-(grew as isize)));
        }
    }

    /// The matches in the view as last drawn, in the columns they are
    /// drawn in: what `state` lists.
    pub fn lit(&self) -> Vec<Lit> {
        (0..self.frame.rows.len()).flat_map(|row| self.lit_on(row)).collect()
    }

    /// The matches on row `row` of the view as last drawn: what the pane
    /// lights there.
    pub fn lit_on(&self, row: usize) -> Vec<Lit> {
        let Some(Found::Matches { matches, current }) = self.find.field.as_ref().map(|f| &f.found) else {
            return Vec::new();
        };
        let (Some(view), Ok(at)) = (self.frame.rows.get(row), u16::try_from(row)) else { return Vec::new() };
        let line = self.screen.scrollbar().offset as usize + row;
        let lit = on_line(matches, line).filter_map(|i| {
            let (from, to) = view.columns_of(matches[i].start..matches[i].end)?;
            Some(Lit { row: at, from, to, current: i == *current })
        });
        lit.collect()
    }

    /// What `state` says of its find: null while the field is closed;
    /// else its words, toggles, count, the match gone to (from 0), what
    /// the field says, what's wrong with a pattern, and what is lit.
    pub fn find_state(&self, languages: &Languages) -> serde_json::Value {
        let Some(field) = &self.find.field else { return serde_json::Value::Null };
        let query = &self.find.query;
        let (count, current) = match &field.found {
            Found::Matches { matches, current } => (matches.len(), Some(*current)),
            _ => (0, None),
        };
        let lit: Vec<serde_json::Value> = self
            .lit()
            .iter()
            .map(|l| serde_json::json!({"row": l.row, "from": l.from, "to": l.to, "current": l.current}))
            .collect();
        serde_json::json!({
            "query": query.text,
            "selected": field.selected,
            "case": query.case == Case::Matched,
            "regex": query.syntax == Syntax::Regex,
            "count": count,
            "current": current,
            "said": field.found.said().map(|said| languages.show(&said).text().to_string()).unwrap_or_default(),
            "error": match &field.found { Found::Broken(why) => Some(why.as_str()), _ => None },
            "lit": lit,
        })
    }

    /// Look, then bring the match gone to into view.
    fn find_and_show(&mut self, now: Instant) {
        self.look(now);
        self.show_current_match();
    }

    /// Look for the query in the screen and its history as they are now:
    /// the match gone to stays the one it was while it still matches,
    /// else it is the first at or after the view's top, else the last.
    fn look(&mut self, now: Instant) {
        let Some(field) = self.find.field.as_mut() else { return };
        let was = field.found.current();
        field.looked_at = now;
        field.looked_size = self.screen.size();
        field.changed = false;
        field.found = found(&self.find.query, &self.screen, was);
    }

    /// Scroll the view so that the match gone to is in it, a third of
    /// the way down, unless it is in view already.
    fn show_current_match(&mut self) {
        let Some(m) = self.find.field.as_ref().and_then(|f| f.found.current()) else { return };
        let view = self.screen.scrollbar();
        let (top, rows) = (view.offset as usize, view.len as usize);
        if (top..top + rows).contains(&m.line) {
            return;
        }
        let to = m.line.saturating_sub(rows / 3);
        self.screen.scroll_viewport(Scroll::Rows(to as isize - top as isize));
    }
}

/// What `query` finds in `screen`'s lines: its history, then its screen
/// (only the screen on the alternate screen, which keeps no
/// history). `was` is the match gone to before.
fn found(query: &Query, screen: &Screen, was: Option<Match>) -> Found {
    if query.text.is_empty() {
        return Found::Nothing;
    }
    let finder = match Finder::new(query) {
        Ok(finder) => finder,
        Err(why) => return Found::Broken(why),
    };
    let mut lines = screen.scrollback();
    lines.extend(screen.rows());
    let matches = finder.find(&lines);
    let top = screen.scrollbar().offset as usize;
    match current(&matches, was, top) {
        Some(current) => Found::Matches { matches, current },
        None => Found::NoMatch,
    }
}

/// The match to go to among `matches`: `was`, where it still matches;
/// else the first at or after the view's top row `top`; else the last.
fn current(matches: &[Match], was: Option<Match>, top: usize) -> Option<usize> {
    let last = matches.len().checked_sub(1)?;
    let same = was.and_then(|w| matches.iter().position(|m| m.line == w.line && m.start == w.start));
    Some(same.or_else(|| matches.iter().position(|m| m.line >= top)).unwrap_or(last))
}

#[cfg(test)]
mod tests;
