//! The diff of the file shown, as the rows the view draws: hunks, lines,
//! side-by-side pairs, folds and notes.

use super::against;
use super::binary::binary_note;
use super::words::words;
use super::{BIG_FILE, DiffLayout, List, View};
use crate::language::messages::changes;
use crate::language::{Message, Theirs};
use std::rc::Rc;
use yori_client::git::diff::{Change, FileDiff, Hunk, LineKind};

/// A byte range of a line that changed within it (a word highlight).
pub type Span = (usize, usize);

/// One line of a diff as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// Which side.
    pub kind: LineKind,
    /// Its number in the old side, if it's there.
    pub old: Option<u32>,
    /// Its number in the new side.
    pub new: Option<u32>,
    /// Its text, tabs as they came.
    pub text: String,
    /// What changed within it, for a changed line paired with another.
    pub words: Vec<Span>,
}

/// One row of the diff as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// A hunk's header, and its place in the file.
    Hunk {
        /// Which hunk (from 0).
        index: usize,
        /// `@@ −38,9 +38,24 @@ impl SessionStore`.
        header: String,
    },
    /// A line (unified).
    Line(Cell),
    /// The old side's line and the new side's, beside each other (side by side).
    Pair(Option<Cell>, Option<Cell>),
    /// Unchanged lines folded away before hunk `before`: "12 unchanged lines".
    Fold {
        /// The hunk they come before.
        before: usize,
        /// How many.
        lines: u32,
    },
    /// Something said in place of a diff: binary, folded, nothing to show.
    Note(Message),
    /// A file over [`BIG_FILE`] changed lines, folded until opened.
    Big(u64),
}

/// What [`View::rows`] built its cached rows from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RowsKey {
    layout: DiffLayout,
    list: List,
    path: String,
    version: u64,
    opened: bool,
    expanded: Vec<usize>,
    blob: bool,
}
impl View {
    /// What a read with no file to list says in place of a diff.
    fn nothing_note(&self) -> Message {
        against::Against::of(&self.compare, self.read.as_ref()).nothing_note()
    }

    /// The diff of the file shown, as rows, in `layout`: built once for
    /// what it shows, not every frame (word highlights cost).
    pub fn rows(&self, layout: DiffLayout) -> Rc<[Row]> {
        let Some((list, file)) = self.file() else {
            return Rc::from(self.unlisted_rows());
        };
        let opened = self.opened.contains(&(list, file.path.clone()));
        if let Some(note) = self.file_note(list, file, opened) {
            return Rc::from(vec![note]);
        }
        let key = self.rows_key(layout, list, file, opened);
        if let Some((built, rows)) = &*self.rows_cache.borrow()
            && *built == key
        {
            return rows.clone();
        }
        let rows: Rc<[Row]> = Rc::from(self.build_rows(layout, list, file));
        *self.rows_cache.borrow_mut() = Some((key, rows.clone()));
        rows
    }

    /// The rows with no file shown: a note when the read listed none.
    fn unlisted_rows(&self) -> Vec<Row> {
        match &self.read {
            Some(_) if self.entries().is_empty() => vec![Row::Note(self.nothing_note())],
            _ => Vec::new(),
        }
    }

    /// The one row said in place of `file`'s diff, if any: it's binary,
    /// it has no lines, or it's big and not opened.
    fn file_note(&self, list: List, file: &FileDiff, opened: bool) -> Option<Row> {
        if file.binary {
            let sizes = self.sizes.get(&(list, file.path.clone()));
            return Some(Row::Note(binary_note(sizes.copied())));
        }
        if file.hunks.is_empty() {
            return Some(Row::Note(no_hunks_note(list, file)));
        }
        let (added, removed) = file.counts();
        (added + removed > BIG_FILE && !opened).then_some(Row::Big(added + removed))
    }

    /// What `file`'s rows are built from: they're built again once any of it changes.
    fn rows_key(&self, layout: DiffLayout, list: List, file: &FileDiff, opened: bool) -> RowsKey {
        RowsKey {
            layout,
            list,
            path: file.path.clone(),
            version: self.version,
            opened,
            expanded: self
                .expanded
                .iter()
                .filter(|(l, p, _)| *l == list && *p == file.path)
                .map(|(_, _, i)| *i)
                .collect(),
            blob: file.old_id.as_ref().is_some_and(|id| self.blobs.contains_key(id)),
        }
    }

    /// The rows of `file` (in `list`), its hunks and folds, built anew.
    fn build_rows(&self, layout: DiffLayout, list: List, file: &FileDiff) -> Vec<Row> {
        let mut rows = Vec::new();
        for (i, hunk) in file.hunks.iter().enumerate() {
            let (gap_start, gap) = gap_before(&file.hunks, i);
            if gap > 0 {
                let blob = file.old_id.as_ref().and_then(|id| self.blobs.get(id));
                match blob.filter(|_| self.expanded.contains(&(list, file.path.clone(), i))) {
                    Some((lines, _)) => {
                        let delta = i64::from(new_first(hunk)) - i64::from(old_first(hunk));
                        for n in gap_start..gap_start + gap {
                            let Some(text) = lines.get(n as usize - 1) else { break };
                            let cell = Cell {
                                kind: LineKind::Context,
                                old: Some(n),
                                new: Some((i64::from(n) + delta).max(0) as u32),
                                text: text.clone(),
                                words: Vec::new(),
                            };
                            rows.push(match layout {
                                DiffLayout::Unified => Row::Line(cell),
                                DiffLayout::SideBySide => Row::Pair(Some(cell.clone()), Some(cell)),
                            });
                        }
                    }
                    None => rows.push(Row::Fold { before: i, lines: gap }),
                }
            }
            rows.push(Row::Hunk { index: i, header: hunk.header().replacen('-', "−", 1) });
            let cells = cells(hunk);
            match layout {
                DiffLayout::Unified => rows.extend(cells.into_iter().map(Row::Line)),
                DiffLayout::SideBySide => rows.extend(pairs(cells)),
            }
        }
        rows
    }

    /// The row each hunk's header is on, in `rows`.
    pub fn hunk_rows(rows: &[Row]) -> Vec<usize> {
        rows.iter().enumerate().filter_map(|(r, row)| matches!(row, Row::Hunk { .. }).then_some(r)).collect()
    }
}
/// What a file with no hunks says: renamed only, a new file not shown,
/// or no lines in `list`.
fn no_hunks_note(list: List, file: &FileDiff) -> Message {
    match file.change {
        Change::Renamed => changes::renamed_from(Theirs::path(file.from.as_deref().unwrap_or("?"))),
        Change::New => changes::new_not_shown(),
        _ => super::super::git_actions::no_lines_note(list),
    }
}

/// A hunk's first old line, as a fold counts (an insertion's comes after its line).
fn old_first(h: &Hunk) -> u32 {
    if h.old_len == 0 { h.old_start + 1 } else { h.old_start }
}

fn new_first(h: &Hunk) -> u32 {
    if h.new_len == 0 { h.new_start + 1 } else { h.new_start }
}

/// The unchanged lines before hunk `i`, in the old side: where they start and how many.
fn gap_before(hunks: &[Hunk], i: usize) -> (u32, u32) {
    let end = if i == 0 { 1 } else { old_first(&hunks[i - 1]) + hunks[i - 1].old_len };
    let first = old_first(&hunks[i]);
    (end, first.saturating_sub(end))
}

/// A hunk's lines, numbered, with word highlights on the changed lines
/// paired up (each removed line of a run with the added line in the same
/// place of the run after it).
fn cells(h: &Hunk) -> Vec<Cell> {
    let mut out = numbered(h);
    highlight_words(&mut out);
    out
}

/// A hunk's lines, each with its number in the old side and the new.
fn numbered(h: &Hunk) -> Vec<Cell> {
    let (mut old, mut new) = (h.old_start, h.new_start);
    let mut out: Vec<Cell> = Vec::with_capacity(h.lines.len());
    for line in &h.lines {
        let (o, n) = match line.kind {
            LineKind::Context => {
                old += 1;
                new += 1;
                (Some(old - 1), Some(new - 1))
            }
            LineKind::Removed => {
                old += 1;
                (Some(old - 1), None)
            }
            LineKind::Added => {
                new += 1;
                (None, Some(new - 1))
            }
        };
        out.push(Cell { kind: line.kind, old: o, new: n, text: line.text.clone(), words: Vec::new() });
    }
    out
}

/// Word highlights: a run of removed lines then a run of added ones,
/// each removed line with the added line in the same place.
fn highlight_words(out: &mut [Cell]) {
    let mut i = 0;
    while i < out.len() {
        if out[i].kind != LineKind::Removed {
            i += 1;
            continue;
        }
        let removed = i;
        while i < out.len() && out[i].kind == LineKind::Removed {
            i += 1;
        }
        let added = i;
        while i < out.len() && out[i].kind == LineKind::Added {
            i += 1;
        }
        let pairs = (added - removed).min(i - added);
        for k in 0..pairs {
            if let Some((a, b)) = words(&out[removed + k].text, &out[added + k].text) {
                out[removed + k].words = a;
                out[added + k].words = b;
            }
        }
    }
}

/// Side by side: context lines on both sides; each run of removed lines
/// beside the run of added lines after it, the shorter padded.
fn pairs(cells: Vec<Cell>) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut removed: Vec<Cell> = Vec::new();
    let mut added: Vec<Cell> = Vec::new();
    let flush = |rows: &mut Vec<Row>, removed: &mut Vec<Cell>, added: &mut Vec<Cell>| {
        let n = removed.len().max(added.len());
        let (mut r, mut a) = (removed.drain(..), added.drain(..));
        for _ in 0..n {
            rows.push(Row::Pair(r.next(), a.next()));
        }
    };
    for cell in cells {
        match cell.kind {
            LineKind::Removed => {
                if !added.is_empty() {
                    flush(&mut rows, &mut removed, &mut added);
                }
                removed.push(cell);
            }
            LineKind::Added => added.push(cell),
            LineKind::Context => {
                flush(&mut rows, &mut removed, &mut added);
                rows.push(Row::Pair(Some(cell.clone()), Some(cell)));
            }
        }
    }
    flush(&mut rows, &mut removed, &mut added);
    rows
}
