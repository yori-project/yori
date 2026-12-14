//! Multi-cursor edit operations on [`Editor`]: typing, deletion, indentation,
//! clipboard copy/cut/paste, and undo/redo transactions.

use super::TAB_WIDTH;
use super::editor::Editor;
use super::history::{EditKind, TextEdit, Transaction};
use super::motions::{line_content, pos_to_line_col, step_left, step_right, step_word_left, step_word_right};
use super::selection::{CursorRange, MultiSelection};
use super::text_ops::leading_indent;
use std::collections::BTreeSet;

impl Editor {
    /// Insert `text` at every cursor (normalizing `\r\n` / `\r` to `\n`).
    pub fn insert_text(&mut self, text: &str) {
        let clean = text.replace("\r\n", "\n").replace('\r', "\n");
        if clean.is_empty() {
            return;
        }
        let kind = if clean.chars().count() == 1 && !clean.chars().next().is_some_and(char::is_whitespace) {
            EditKind::Typing
        } else {
            EditKind::Discrete
        };
        let replacements = vec![clean; self.selection.ranges().len()];
        self.replace_ranges(&replacements, kind);
    }

    /// Insert a newline at every cursor, auto-indenting to match the cursor's line.
    pub fn insert_newline(&mut self) {
        let replacements: Vec<String> = self
            .selection
            .ranges()
            .iter()
            .map(|r| {
                let (line, col) = pos_to_line_col(&self.rope, r.start());
                let indent = leading_indent(&line_content(&self.rope, line));
                let trimmed: String = indent.chars().take(col).collect();
                format!("\n{trimmed}")
            })
            .collect();
        self.replace_ranges(&replacements, EditKind::Discrete);
    }

    /// Backspace at every cursor (deleting selections, else one grapheme left).
    pub fn backspace(&mut self) {
        let targets: Vec<(usize, usize)> = self
            .selection
            .ranges()
            .iter()
            .map(|r| if !r.is_empty() { (r.start(), r.end()) } else { (step_left(&self.rope, r.head), r.head) })
            .collect();
        let kind = if self.selection.has_selection() { EditKind::Discrete } else { EditKind::Deleting };
        self.delete_spans(&targets, kind);
    }

    /// Forward delete at every cursor (deleting selections, else one grapheme right).
    pub fn delete_forward(&mut self) {
        let targets: Vec<(usize, usize)> = self
            .selection
            .ranges()
            .iter()
            .map(|r| if !r.is_empty() { (r.start(), r.end()) } else { (r.head, step_right(&self.rope, r.head)) })
            .collect();
        let kind = if self.selection.has_selection() { EditKind::Discrete } else { EditKind::Deleting };
        self.delete_spans(&targets, kind);
    }

    /// Delete one word before every cursor (`⌥⌫` / `Ctrl+⌫`).
    pub fn backspace_word(&mut self) {
        let targets: Vec<(usize, usize)> = self
            .selection
            .ranges()
            .iter()
            .map(|r| if !r.is_empty() { (r.start(), r.end()) } else { (step_word_left(&self.rope, r.head), r.head) })
            .collect();
        self.delete_spans(&targets, EditKind::Discrete);
    }

    /// Delete one word after every cursor (`⌥Del` / `Ctrl+Del`).
    pub fn delete_word_forward(&mut self) {
        let targets: Vec<(usize, usize)> = self
            .selection
            .ranges()
            .iter()
            .map(|r| if !r.is_empty() { (r.start(), r.end()) } else { (r.head, step_word_right(&self.rope, r.head)) })
            .collect();
        self.delete_spans(&targets, EditKind::Discrete);
    }

    /// Delete back to the start of the line at every cursor (`⌘⌫`).
    pub fn backspace_line(&mut self) {
        let targets: Vec<(usize, usize)> = self
            .selection
            .ranges()
            .iter()
            .map(|r| {
                if !r.is_empty() {
                    return (r.start(), r.end());
                }
                let (line, col) = pos_to_line_col(&self.rope, r.head);
                if col == 0 { (r.head.saturating_sub(1), r.head) } else { (self.rope.line_to_char(line), r.head) }
            })
            .collect();
        self.delete_spans(&targets, EditKind::Discrete);
    }

    /// `Tab`: indent touched lines when anything is selected, else insert indentation.
    pub fn indent(&mut self) {
        let unit = self.indent_unit();
        if !self.selection.has_selection() {
            let replacements = vec![unit.to_string(); self.selection.ranges().len()];
            self.replace_ranges(&replacements, EditKind::Discrete);
            return;
        }
        let lines = self.touched_lines();
        let before = self.selection.clone();
        let mut edits = Vec::with_capacity(lines.len());
        let unit_chars = unit.chars().count();
        let mut next_ranges = self.selection.ranges().to_vec();
        for line in lines {
            let start = self.rope.line_to_char(line);
            let edit = TextEdit { start, deleted: String::new(), inserted: unit.to_string() };
            edit.apply_forward(&mut self.rope);
            edits.push(edit);
            for r in &mut next_ranges {
                if r.anchor >= start {
                    r.anchor += unit_chars;
                }
                if r.head >= start {
                    r.head += unit_chars;
                }
            }
        }
        self.selection = MultiSelection::from_ranges(next_ranges, before.primary_index());
        self.record(edits, before, EditKind::Discrete);
    }

    /// `Shift+Tab`: remove one indent level from every line holding a cursor.
    pub fn outdent(&mut self) {
        let lines = self.touched_lines();
        let before = self.selection.clone();
        let mut edits = Vec::new();
        let mut next_ranges = self.selection.ranges().to_vec();
        for line in lines {
            let start = self.rope.line_to_char(line);
            let remove = outdent_chars(&line_content(&self.rope, line));
            if remove == 0 {
                continue;
            }
            let deleted = self.rope.slice(start..start + remove).to_string();
            let edit = TextEdit { start, deleted, inserted: String::new() };
            edit.apply_forward(&mut self.rope);
            edits.push(edit);
            for r in &mut next_ranges {
                r.anchor = shift_after_delete(r.anchor, start, remove);
                r.head = shift_after_delete(r.head, start, remove);
            }
        }
        if !edits.is_empty() {
            self.selection = MultiSelection::from_ranges(next_ranges, before.primary_index());
            self.record(edits, before, EditKind::Discrete);
        }
    }

    /// Selected text joined by `\n`, or `None` if no cursor has a selection.
    pub fn selection_text(&self) -> Option<String> {
        if !self.selection.has_selection() {
            return None;
        }
        let parts: Vec<String> = self
            .selection
            .ranges()
            .iter()
            .filter(|r| !r.is_empty())
            .map(|r| self.rope.slice(r.start()..r.end()).to_string())
            .collect();
        Some(parts.join("\n"))
    }

    /// Cut selections (or cut each cursor's current line when nothing is selected).
    pub fn cut(&mut self) -> Option<String> {
        if let Some(text) = self.selection_text() {
            let empty = vec![String::new(); self.selection.ranges().len()];
            self.replace_ranges(&empty, EditKind::Discrete);
            return Some(text);
        }
        let lines = self.touched_lines();
        if lines.is_empty() {
            return None;
        }
        let mut copied = Vec::with_capacity(lines.len());
        let mut spans = Vec::with_capacity(lines.len());
        for line in lines {
            copied.push(line_content(&self.rope, line));
            let start = self.rope.line_to_char(line);
            let end =
                if line + 1 < self.rope.len_lines() { self.rope.line_to_char(line + 1) } else { self.rope.len_chars() };
            spans.push((start, end));
        }
        self.delete_spans(&spans, EditKind::Discrete);
        Some(copied.join("\n"))
    }

    /// Paste `text`: if multiple cursors are active and `text` has one line per
    /// cursor, distribute one line to each cursor; else paste whole text at each.
    pub fn paste(&mut self, text: &str) {
        let clean = text.replace("\r\n", "\n").replace('\r', "\n");
        let count = self.selection.ranges().len();
        let pieces: Vec<String> = if count > 1 {
            let split: Vec<&str> = clean.split('\n').collect();
            if split.len() == count { split.into_iter().map(str::to_string).collect() } else { vec![clean; count] }
        } else {
            vec![clean]
        };
        self.replace_ranges(&pieces, EditKind::Discrete);
    }

    /// Undo the latest edit transaction.
    pub fn undo(&mut self) -> bool {
        let Some(restored) = self.history.undo(&mut self.rope) else { return false };
        self.selection = restored;
        self.bump_generation();
        true
    }

    /// Redo the latest undone edit transaction.
    pub fn redo(&mut self) -> bool {
        let Some(restored) = self.history.redo(&mut self.rope) else { return false };
        self.selection = restored;
        self.bump_generation();
        true
    }

    fn replace_ranges(&mut self, replacements: &[String], kind: EditKind) {
        let before = self.selection.clone();
        let mut edits = Vec::with_capacity(before.ranges().len());
        let mut next = Vec::with_capacity(before.ranges().len());
        let mut delta: isize = 0;

        for (r, repl) in before.ranges().iter().zip(replacements.iter()) {
            let start = r.start().saturating_add_signed(delta);
            let end = r.end().saturating_add_signed(delta);
            let deleted = self.rope.slice(start..end).to_string();
            let ins_chars = repl.chars().count();
            let del_chars = end - start;
            let edit = TextEdit { start, deleted, inserted: repl.clone() };
            edit.apply_forward(&mut self.rope);
            edits.push(edit);
            next.push(CursorRange::caret(start + ins_chars));
            delta += ins_chars as isize - del_chars as isize;
        }
        self.selection = MultiSelection::from_ranges(next, before.primary_index());
        self.record(edits, before, kind);
    }

    fn delete_spans(&mut self, spans: &[(usize, usize)], kind: EditKind) {
        let before = self.selection.clone();
        let mut edits = Vec::with_capacity(spans.len());
        let mut next = Vec::with_capacity(spans.len());
        let mut delta: isize = 0;
        let mut prev_end = 0usize;

        for &(raw_start, raw_end) in spans {
            let s = raw_start.max(prev_end);
            let e = raw_end.max(s);
            prev_end = e;
            let start = s.saturating_add_signed(delta);
            let end = e.saturating_add_signed(delta);
            if end > start {
                let deleted = self.rope.slice(start..end).to_string();
                let edit = TextEdit { start, deleted, inserted: String::new() };
                edit.apply_forward(&mut self.rope);
                edits.push(edit);
                delta -= (end - start) as isize;
            }
            next.push(CursorRange::caret(start));
        }
        self.selection = MultiSelection::from_ranges(next, before.primary_index());
        if !edits.is_empty() {
            self.record(edits, before, kind);
        }
    }

    fn record(&mut self, edits: Vec<TextEdit>, before: MultiSelection, kind: EditKind) {
        if edits.is_empty() {
            return;
        }
        self.bump_generation();
        self.history.push(Transaction { edits, before, after: self.selection.clone(), kind });
    }

    fn touched_lines(&self) -> Vec<usize> {
        let mut lines = BTreeSet::new();
        for r in self.selection.ranges() {
            let first = self.rope.char_to_line(r.start());
            let last_char = if !r.is_empty() && r.end() > r.start() { r.end() - 1 } else { r.end() };
            let last = self.rope.char_to_line(last_char.min(self.rope.len_chars()));
            for l in first..=last {
                lines.insert(l);
            }
        }
        lines.into_iter().collect()
    }

    fn indent_unit(&self) -> &'static str {
        let uses_tabs = (0..self.rope.len_lines().min(64)).any(|i| self.rope.line(i).get_char(0) == Some('\t'));
        if uses_tabs { "\t" } else { "    " }
    }
}

fn outdent_chars(line: &str) -> usize {
    if line.starts_with('\t') { 1 } else { line.chars().take(TAB_WIDTH).take_while(|&c| c == ' ').count() }
}

fn shift_after_delete(pos: usize, start: usize, removed: usize) -> usize {
    if pos <= start {
        pos
    } else if pos <= start + removed {
        start
    } else {
        pos - removed
    }
}
