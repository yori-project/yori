//! The file viewer: a tab of its own showing one
//! file of one machine, read-only, read by that machine's daemon. What a
//! file's bytes become on screen is decided here, with no window, so it is
//! tested on its own: binary files are said so and never drawn, a file
//! past 8 MiB is its first 8 MiB and said cut, UTF-8 and UTF-16 with its
//! byte-order mark are read as text, control characters are shown escaped, never interpreted,
//! and lines past 10 000 characters are cut in the view.
//!
//! Viewer tabs are this device's own: never in a
//! session's structure, so a file's name never reaches a collaborator
//! through the layout.

use super::machines::{MachineId, Place};
use crate::language::Said;
use std::path::{Path, PathBuf};
use yori_client::files::Stamp;
use yori_client::find::{Finder, Match, Query};

mod doc;
mod editor;
mod edits;
mod history;
mod location;
mod motions;
mod selection;
mod sync;
mod text_ops;
pub(crate) mod viewport;

pub use doc::{Doc, Encoding, decode, prepare, roles_of, shown_lines, size_words, too_big_to_highlight};
pub use editor::Editor;
pub(crate) use location::Cursor;
pub use selection::{CursorRange, MultiSelection};
pub(crate) use sync::ReadMode;
pub use text_ops::LineEnding;
pub(crate) use text_ops::char_visual_width;

/// Files up to this size re-highlight synchronously on edit (sub-millisecond).
/// Larger files up to [`HIGHLIGHT_MAX`] re-highlight off the UI thread.
pub const INLINE_HIGHLIGHT_MAX: u64 = 64 << 10;

/// The most viewer tabs open: the least recently shown closes.
pub const MAX_VIEWERS: usize = 32;
/// A NUL byte in this much of a file's start makes it binary.
pub const BINARY_PROBE: usize = 8 << 10;
/// Files up to this are highlighted, and read again when shown.
pub const HIGHLIGHT_MAX: u64 = 1 << 20;
/// Files up to this are searched as the find field is typed in; a
/// bigger one on Enter, so a keystroke never searches megabytes.
pub const FIND_AS_TYPED_MAX: u64 = HIGHLIGHT_MAX;
/// Lines are cut in the view past this many characters.
pub const MAX_LINE_CHARS: usize = 10_000;
/// A tab is drawn as this many spaces.
pub const TAB_WIDTH: usize = 4;

/// What a viewer tab shows now.
#[derive(Debug, Clone, PartialEq)]
pub enum Shown {
    /// Being read for the first time.
    Reading,
    /// Read: its text (or that it's binary).
    Doc(Box<Doc>),
    /// It couldn't be read, and why, in the daemon's words.
    Failed(Said),
}

/// A selection in the viewer: from one (line, character) to another,
/// either way round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    /// Where the drag started.
    pub from: (usize, usize),
    /// Where it is now.
    pub to: (usize, usize),
}

impl Selection {
    /// Its two ends, the earlier first.
    pub fn ordered(&self) -> ((usize, usize), (usize, usize)) {
        if self.from <= self.to { (self.from, self.to) } else { (self.to, self.from) }
    }
}

/// One viewer tab.
#[derive(Debug, Clone, PartialEq)]
pub struct Viewer {
    /// The file's machine.
    pub machine: MachineId,
    /// The file, as it was asked for: relative to its machine's home
    /// (`src/main.rs`) or absolute.
    pub path: String,
    /// The session whose group it sits in, if any: the focused
    /// pane's when it was opened, if that session is on the file's machine.
    pub place: Option<Place>,
    /// Its path there as its daemon resolved it, once read.
    pub file: Option<PathBuf>,
    /// What it shows.
    pub shown: Shown,
    /// The stamp of what it shows: a read with the same one isn't redrawn.
    pub stamp: Option<Stamp>,
    /// A read of it is in flight.
    pub reading: bool,
    /// Inclusive zero-based line tint, independent of editing.
    pub highlight_lines: Option<(usize, usize)>,
    pub(crate) pending_location: Option<location::Location>,
    pub(crate) read_again: Option<ReadMode>,
    pub(crate) read_stamp: Option<Stamp>,
    pub(crate) reload_generation: Option<u64>,
    /// How many reads of it have come back, its answer or why not.
    pub reads: u64,
    /// The first line in view.
    pub top: usize,
    /// Horizontal scroll offset in visual columns.
    pub left: usize,
    /// Lines in view, as last drawn.
    pub rows: usize,
    /// Text columns in view, as last drawn.
    pub cols: usize,
    /// When it was last shown (for the least recently shown).
    pub shown_at: u64,
    /// What `viewer.find` looks for, and the match it went to.
    pub find: Option<Find>,
    /// What is selected, to copy (used in read-only mode).
    pub selection: Option<Selection>,
    /// Forced read-only (e.g., worktrees file preview).
    pub read_only: bool,
    /// Lossless multi-cursor editor state when the file is editable.
    pub editor: Option<Editor>,
    /// A save to the daemon is in flight.
    pub saving: bool,
    /// Buffer generation snapshot of the save in flight.
    pub save_gen: Option<u64>,
    /// File changed on disk since it was read: message for Reload / Overwrite UX.
    pub conflict: Option<Said>,
    /// Whether syntax spans are stale and need a background re-highlight.
    pub highlight_stale: bool,
}

/// A search in a viewer (`viewer.find`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Find {
    /// What it looks for (plain text, case ignored).
    pub query: String,
    /// Each match, in line order (the client crate's find).
    pub matches: Vec<Match>,
    /// The match gone to, if any.
    pub current: Option<usize>,
}

impl Find {
    /// The matches on `line`, by their index.
    pub fn on_line(&self, line: usize) -> std::ops::Range<usize> {
        yori_client::find::on_line(&self.matches, line)
    }
}

impl Viewer {
    /// A tab for `path` of `machine`, not read yet.
    pub fn new(machine: MachineId, path: String, place: Option<Place>) -> Viewer {
        Viewer {
            machine,
            path,
            place,
            file: None,
            shown: Shown::Reading,
            stamp: None,
            reading: false,
            highlight_lines: None,
            pending_location: None,
            read_again: None,
            read_stamp: None,
            reload_generation: None,
            reads: 0,
            top: 0,
            left: 0,
            rows: 0,
            cols: 80,
            shown_at: 0,
            find: None,
            selection: None,
            read_only: false,
            editor: None,
            saving: false,
            save_gen: None,
            conflict: None,
            highlight_stale: false,
        }
    }

    /// A viewer tab that stays strictly read-only (e.g. worktrees preview).
    pub fn new_read_only(machine: MachineId, path: String, place: Option<Place>) -> Viewer {
        let mut v = Self::new(machine, path, place);
        v.read_only = true;
        v
    }

    /// Whether this tab can currently be edited.
    pub fn is_editable(&self) -> bool {
        self.editor.is_some()
    }

    /// Whether the editor holds unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.editor.as_ref().is_some_and(Editor::is_dirty)
    }

    pub(crate) fn has_pending_edits(&self) -> bool {
        self.is_dirty() || self.saving
    }

    /// Active IME preedit text in the editor, if any.
    pub fn marked(&self) -> Option<&str> {
        self.editor.as_ref().and_then(|e| e.marked.as_deref())
    }

    /// The file's name, for its tab.
    pub fn name(&self) -> String {
        let path = self.file.as_deref().unwrap_or(Path::new(&self.path));
        path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.path.clone())
    }

    /// Its text, if it has been read and isn't binary.
    pub fn doc(&self) -> Option<&Doc> {
        match &self.shown {
            Shown::Doc(d) if !d.binary => Some(d),
            _ => None,
        }
    }

    /// Whether it may be read again by itself (shown again, the window's
    /// focus): only a clean file of at most [`HIGHLIGHT_MAX`].
    pub fn rereads(&self) -> bool {
        if self.has_pending_edits() {
            return false;
        }
        match &self.shown {
            Shown::Doc(d) => d.size <= HIGHLIGHT_MAX,
            Shown::Reading => false,
            Shown::Failed(_) => true,
        }
    }

    /// Take a read of it: whether what it shows changed, `false` if it
    /// showed the same already (its stamp unchanged), so nothing is redrawn.
    pub fn take_read(&mut self, file: PathBuf, stamp: Stamp, doc: Doc) -> bool {
        self.reading = false;
        self.file = Some(file);
        if self.stamp == Some(stamp) && matches!(self.shown, Shown::Doc(_)) && !self.is_dirty() {
            self.apply_location();
            return false;
        }
        self.stamp = Some(stamp);
        self.conflict = None;
        self.highlight_stale = false;
        self.refresh_editor(&doc);
        let end = doc.lines.len().saturating_sub(1);
        self.highlight_lines = self
            .highlight_lines
            .filter(|(first, _)| !doc.binary && *first <= end)
            .map(|(first, last)| (first, last.min(end)));
        self.shown = Shown::Doc(Box::new(doc));
        self.scroll(0);
        self.selection = None;
        if let Some(find) = self.find.take() {
            let top = self.top;
            self.search(&find.query);
            self.top = top;
        }
        self.apply_location();
        true
    }

    /// A read failed: say why (what it showed before is kept unless it
    /// had shown nothing yet).
    pub fn take_failure(&mut self, why: Said) {
        self.reading = false;
        if !matches!(self.shown, Shown::Doc(_)) {
            self.shown = Shown::Failed(why);
        }
    }

    /// Scroll vertically by `lines` (negative: up), within the file.
    pub fn scroll(&mut self, lines: isize) {
        let total = self.doc().map_or(0, |d| d.lines.len());
        let last = total.saturating_sub(self.rows.max(1));
        self.top = self.top.saturating_add_signed(lines).min(last);
    }

    /// Scroll horizontally by `cols` visual columns (negative: left).
    pub fn scroll_horizontal(&mut self, cols: isize) {
        self.left = self.left.saturating_add_signed(cols);
    }

    /// The lines in view, as drawn (`state`'s `viewer.rows`).
    pub fn rows_in_view(&self) -> &[String] {
        match self.doc() {
            Some(d) => {
                let from = self.top.min(d.lines.len());
                let to = (from + self.rows.max(1)).min(d.lines.len());
                &d.lines[from..to]
            }
            None => &[],
        }
    }

    /// Look for `query` (plain text, case ignored) and go to the first
    /// match at or after the top line; an empty query ends the search.
    pub fn search(&mut self, query: &str) {
        if query.is_empty() {
            self.find = None;
            return;
        }
        let finder = Finder::new(&Query { text: query.to_string(), ..Query::default() });
        // Plain text fails only past the pattern's size bound: then
        // nothing is found.
        let matches = match (self.doc(), finder) {
            (Some(d), Ok(finder)) => finder.find(&d.lines),
            _ => Vec::new(),
        };
        let current = matches.iter().position(|m| m.line >= self.top).or((!matches.is_empty()).then_some(0));
        self.find = Some(Find { query: query.to_string(), matches, current });
        self.go_to_match();
    }

    /// Whether the find field searches as typed: a file of at most
    /// [`FIND_AS_TYPED_MAX`]; a bigger one is searched on Enter.
    pub fn finds_as_typed(&self) -> bool {
        self.doc().is_none_or(|d| d.size <= FIND_AS_TYPED_MAX)
    }

    /// Go to the next match (or the previous: `-1`), wrapping.
    pub fn next_match(&mut self, step: isize) {
        let Some(find) = self.find.as_mut() else { return };
        if find.matches.is_empty() {
            return;
        }
        let n = find.matches.len() as isize;
        let at = find.current.map_or(0, |c| c as isize);
        find.current = Some((at + step).rem_euclid(n) as usize);
        self.go_to_match();
    }

    /// Bring the current match into view.
    fn go_to_match(&mut self) {
        let Some(line) = self.find.as_ref().and_then(|f| f.current.map(|c| f.matches[c].line)) else { return };
        let rows = self.rows.max(1);
        if line < self.top || line >= self.top + rows {
            self.top = line.saturating_sub(rows / 3);
        }
    }

    /// The selected text, as plain text (lines joined by `\n`).
    pub fn selection_text(&self) -> Option<String> {
        if let Some(ed) = &self.editor
            && let Some(text) = ed.selection_text()
        {
            return Some(text);
        }
        let d = self.doc()?;
        let ((l0, c0), (l1, c1)) = self.selection?.ordered();
        if (l0, c0) == (l1, c1) {
            return None;
        }
        let mut out = String::new();
        for l in l0..=l1.min(d.lines.len().saturating_sub(1)) {
            let line = &d.lines[l];
            let chars: Vec<char> = line.chars().collect();
            let from = if l == l0 { c0.min(chars.len()) } else { 0 };
            let to = if l == l1 { c1.min(chars.len()) } else { chars.len() };
            out.extend(&chars[from..to.max(from)]);
            if l != l1 {
                out.push('\n');
            }
        }
        Some(out)
    }

    /// Select the whole file.
    pub fn select_all(&mut self) {
        if let Some(ed) = &mut self.editor {
            ed.select_all();
            return;
        }
        if let Some(d) = self.doc() {
            let last = d.lines.len().saturating_sub(1);
            let end = d.lines.get(last).map_or(0, |l| l.chars().count());
            self.selection = Some(Selection { from: (0, 0), to: (last, end) });
        }
    }
}

#[cfg(test)]
mod editor_tests;
#[cfg(test)]
mod tests;
