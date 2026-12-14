//! Cursor motion, pointer selection, and multi-cursor placement on [`Editor`].

use super::editor::Editor;
use super::selection::{CursorRange, MultiSelection};
use super::text_ops::{
    char_col_of, first_non_blank, next_grapheme, prev_grapheme, visual_col_of, word_bounds, word_left, word_right,
};

impl Editor {
    /// Move every cursor left one grapheme (or collapse selection to its start).
    pub fn move_left(&mut self, extend: bool) {
        self.history.break_coalesce();
        let rope = &self.rope;
        self.selection.map_each(|r| {
            if !extend && !r.is_empty() {
                return CursorRange::caret(r.start());
            }
            let head = step_left(rope, r.head);
            CursorRange { anchor: if extend { r.anchor } else { head }, head, preferred_col: None }
        });
    }

    /// Move every cursor right one grapheme (or collapse selection to its end).
    pub fn move_right(&mut self, extend: bool) {
        self.history.break_coalesce();
        let rope = &self.rope;
        self.selection.map_each(|r| {
            if !extend && !r.is_empty() {
                return CursorRange::caret(r.end());
            }
            let head = step_right(rope, r.head);
            CursorRange { anchor: if extend { r.anchor } else { head }, head, preferred_col: None }
        });
    }

    /// Move every cursor left by one word/token.
    pub fn move_word_left(&mut self, extend: bool) {
        self.history.break_coalesce();
        let rope = &self.rope;
        self.selection.map_each(|r| {
            let head = step_word_left(rope, r.head);
            CursorRange { anchor: if extend { r.anchor } else { head }, head, preferred_col: None }
        });
    }

    /// Move every cursor right by one word/token.
    pub fn move_word_right(&mut self, extend: bool) {
        self.history.break_coalesce();
        let rope = &self.rope;
        self.selection.map_each(|r| {
            let head = step_word_right(rope, r.head);
            CursorRange { anchor: if extend { r.anchor } else { head }, head, preferred_col: None }
        });
    }

    /// Move every cursor vertically by `delta` lines, preserving visual column.
    pub fn move_vertical(&mut self, delta: isize, extend: bool) {
        self.history.break_coalesce();
        let rope = &self.rope;
        let total = rope.len_lines();
        self.selection.map_each(|r| {
            let (line, col) = pos_to_line_col(rope, r.head);
            let line_str = line_content(rope, line);
            let vis = r.preferred_col.unwrap_or_else(|| visual_col_of(&line_str, col));
            let target_line = line.saturating_add_signed(delta).min(total.saturating_sub(1));
            let head = if target_line == line && delta < 0 {
                0
            } else if target_line == line && delta > 0 {
                rope.len_chars()
            } else {
                let target_str = line_content(rope, target_line);
                rope.line_to_char(target_line) + char_col_of(&target_str, vis)
            };
            CursorRange { anchor: if extend { r.anchor } else { head }, head, preferred_col: Some(vis) }
        });
    }

    /// Smart Home: toggle between first non-blank character and column 0.
    pub fn move_line_start(&mut self, extend: bool) {
        self.history.break_coalesce();
        let rope = &self.rope;
        self.selection.map_each(|r| {
            let (line, col) = pos_to_line_col(rope, r.head);
            let indent = first_non_blank(&line_content(rope, line));
            let target_col = if col == indent { 0 } else { indent };
            let head = rope.line_to_char(line) + target_col;
            CursorRange { anchor: if extend { r.anchor } else { head }, head, preferred_col: None }
        });
    }

    /// Move every cursor to the end of its line.
    pub fn move_line_end(&mut self, extend: bool) {
        self.history.break_coalesce();
        let rope = &self.rope;
        self.selection.map_each(|r| {
            let (line, _) = pos_to_line_col(rope, r.head);
            let head = rope.line_to_char(line) + line_content_len(rope, line);
            CursorRange { anchor: if extend { r.anchor } else { head }, head, preferred_col: None }
        });
    }

    /// Move to start of document.
    pub fn move_doc_start(&mut self, extend: bool) {
        self.history.break_coalesce();
        let anchor = if extend { self.selection.primary().anchor } else { 0 };
        self.selection = MultiSelection::single(CursorRange::new(anchor, 0));
    }

    /// Move to end of document.
    pub fn move_doc_end(&mut self, extend: bool) {
        self.history.break_coalesce();
        let end = self.rope.len_chars();
        let anchor = if extend { self.selection.primary().anchor } else { end };
        self.selection = MultiSelection::single(CursorRange::new(anchor, end));
    }

    /// Select the entire document.
    pub fn select_all(&mut self) {
        self.history.break_coalesce();
        self.selection = MultiSelection::single(CursorRange::new(0, self.rope.len_chars()));
    }

    /// Collapse multiple cursors to the primary cursor (`Escape`). Returns `true`
    /// if multiple cursors were collapsed.
    pub fn collapse_cursors(&mut self) -> bool {
        if !self.selection.is_multi() {
            return false;
        }
        self.selection.collapse_to_primary();
        true
    }

    /// Add a cursor on the line above the topmost cursor (`dir < 0`) or below
    /// the bottommost cursor (`dir > 0`).
    pub fn add_cursor_vertical(&mut self, dir: isize) {
        self.history.break_coalesce();
        let ranges = self.selection.ranges();
        let edge = if dir < 0 { ranges[0] } else { ranges[ranges.len() - 1] };
        let (line, col) = pos_to_line_col(&self.rope, edge.head);
        let target_line = if dir < 0 {
            let Some(prev) = line.checked_sub(1) else { return };
            prev
        } else {
            let next = line + 1;
            if next >= self.rope.len_lines() {
                return;
            }
            next
        };
        let vis = edge.preferred_col.unwrap_or_else(|| visual_col_of(&line_content(&self.rope, line), col));
        let target_str = line_content(&self.rope, target_line);
        let pos = self.rope.line_to_char(target_line) + char_col_of(&target_str, vis);
        self.selection.add(CursorRange { anchor: pos, head: pos, preferred_col: Some(vis) });
    }

    /// `⌘D` / `Ctrl+D`: if the primary cursor is empty, select the word under it;
    /// otherwise find the next unselected occurrence and add a cursor there.
    pub fn select_next_occurrence(&mut self) -> bool {
        self.history.break_coalesce();
        let primary = self.selection.primary();
        if primary.is_empty() {
            let (line, col) = pos_to_line_col(&self.rope, primary.head);
            let text = line_content(&self.rope, line);
            let (ws, we) = word_bounds(&text, col);
            if ws == we {
                return false;
            }
            let base = self.rope.line_to_char(line);
            *self.selection.primary_mut() = CursorRange::new(base + ws, base + we);
            self.selection.normalize();
            return true;
        }

        let needle = self.rope.slice(primary.start()..primary.end()).to_string();
        if needle.is_empty() {
            return false;
        }
        let haystack = self.rope.to_string();
        let needle_bytes = needle.len();
        let after_byte = self.rope.char_to_byte(primary.end());

        let found_byte = self.find_unselected(&haystack, &needle, after_byte..haystack.len()).or_else(|| {
            let before_end = (after_byte + needle_bytes).min(haystack.len());
            self.find_unselected(&haystack, &needle, 0..before_end)
        });

        let Some(byte_at) = found_byte else { return false };
        let start = self.rope.byte_to_char(byte_at);
        let end = self.rope.byte_to_char(byte_at + needle_bytes);
        self.selection.add(CursorRange::new(start, end));
        true
    }

    /// Single click at visual `(line, vis_col)`.
    pub fn click(&mut self, line: usize, vis_col: usize, shift: bool, alt: bool) {
        self.history.break_coalesce();
        let pos = self.offset_at_visual(line, vis_col);
        if alt {
            self.selection.toggle_caret(pos);
        } else if shift {
            self.selection.primary_mut().head = pos;
            self.selection.primary_mut().preferred_col = None;
            self.selection.normalize();
        } else {
            self.selection = MultiSelection::caret(pos);
        }
    }

    /// Double click: select word at visual `(line, vis_col)`.
    pub fn double_click(&mut self, line: usize, vis_col: usize, alt: bool) {
        self.history.break_coalesce();
        let line = line.min(self.rope.len_lines().saturating_sub(1));
        let text = line_content(&self.rope, line);
        let col = char_col_of(&text, vis_col);
        let (ws, we) = word_bounds(&text, col);
        let base = self.rope.line_to_char(line);
        let range = CursorRange::new(base + ws, base + we);
        if alt {
            self.selection.add(range);
        } else {
            self.selection = MultiSelection::single(range);
        }
    }

    /// Triple click: select whole line at `line` (including its line break if not last).
    pub fn triple_click(&mut self, line: usize, alt: bool) {
        self.history.break_coalesce();
        let line = line.min(self.rope.len_lines().saturating_sub(1));
        let start = self.rope.line_to_char(line);
        let end =
            if line + 1 < self.rope.len_lines() { self.rope.line_to_char(line + 1) } else { self.rope.len_chars() };
        let range = CursorRange::new(start, end);
        if alt {
            self.selection.add(range);
        } else {
            self.selection = MultiSelection::single(range);
        }
    }

    /// Extend the primary cursor while dragging to visual `(line, vis_col)`.
    pub fn drag_to(&mut self, line: usize, vis_col: usize) {
        let pos = self.offset_at_visual(line, vis_col);
        let primary = self.selection.primary_mut();
        primary.head = pos;
        primary.preferred_col = None;
        self.selection.normalize();
    }

    /// Find the first byte offset of `needle` in `haystack[range]` whose char
    /// range doesn't overlap any range in `self.selection`.
    fn find_unselected(&self, haystack: &str, needle: &str, range: std::ops::Range<usize>) -> Option<usize> {
        let mut cursor = range.start;
        while cursor < range.end {
            let rel = haystack[cursor..range.end].find(needle)?;
            let at = cursor + rel;
            let cs = self.rope.byte_to_char(at);
            let ce = self.rope.byte_to_char(at + needle.len());
            let overlaps = self.selection.ranges().iter().any(|r| cs < r.end() && r.start() < ce);
            if !overlaps {
                return Some(at);
            }
            cursor = at + needle.len().max(1);
        }
        None
    }
}

pub(super) fn pos_to_line_col(rope: &ropey::Rope, pos: usize) -> (usize, usize) {
    let pos = pos.min(rope.len_chars());
    let line = rope.char_to_line(pos);
    (line, pos - rope.line_to_char(line))
}

pub(super) fn line_content(rope: &ropey::Rope, line: usize) -> String {
    let s = rope.line(line).to_string();
    s.strip_suffix('\n').unwrap_or(&s).to_string()
}

pub(super) fn line_content_len(rope: &ropey::Rope, line: usize) -> usize {
    let slice = rope.line(line);
    let len = slice.len_chars();
    if len > 0 && slice.char(len - 1) == '\n' { len - 1 } else { len }
}

pub(super) fn step_left(rope: &ropey::Rope, pos: usize) -> usize {
    if pos == 0 {
        return 0;
    }
    let (line, col) = pos_to_line_col(rope, pos);
    if col == 0 {
        return pos - 1;
    }
    rope.line_to_char(line) + prev_grapheme(&line_content(rope, line), col)
}

pub(super) fn step_right(rope: &ropey::Rope, pos: usize) -> usize {
    if pos >= rope.len_chars() {
        return rope.len_chars();
    }
    let (line, col) = pos_to_line_col(rope, pos);
    let text = line_content(rope, line);
    if col >= text.chars().count() {
        return (pos + 1).min(rope.len_chars());
    }
    rope.line_to_char(line) + next_grapheme(&text, col)
}

pub(super) fn step_word_left(rope: &ropey::Rope, pos: usize) -> usize {
    if pos == 0 {
        return 0;
    }
    let (line, col) = pos_to_line_col(rope, pos);
    if col == 0 {
        return pos - 1;
    }
    rope.line_to_char(line) + word_left(&line_content(rope, line), col)
}

pub(super) fn step_word_right(rope: &ropey::Rope, pos: usize) -> usize {
    if pos >= rope.len_chars() {
        return rope.len_chars();
    }
    let (line, col) = pos_to_line_col(rope, pos);
    let text = line_content(rope, line);
    if col >= text.chars().count() {
        return (pos + 1).min(rope.len_chars());
    }
    rope.line_to_char(line) + word_right(&text, col)
}
