//! Transaction-based undo/redo history for the inline editor.
//!
//! Each transaction stores forward-ordered edits (applied sequentially in char
//! offsets), so undo replays them in reverse and redo replays them forward.
//! Consecutive typing or deleting runs coalesce into one undo step unless
//! crossing the saved point or a cursor move.

use super::selection::MultiSelection;
use ropey::Rope;

/// Maximum undo transactions retained per open file.
const MAX_UNDO: usize = 500;

/// Coarse edit kind used to decide whether two adjacent transactions coalesce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    /// Single-character typing (coalesces consecutive non-whitespace typing).
    Typing,
    /// Single-character deletion (coalesces consecutive backspace/delete).
    Deleting,
    /// Multi-character paste, newline, indent, cut, etc. (never coalesces).
    Discrete,
}

/// One atomic replacement applied to the rope at char offset `start`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    /// Char offset in the rope at the moment this edit runs.
    pub start: usize,
    /// Text removed starting at `start`.
    pub deleted: String,
    /// Text inserted at `start`.
    pub inserted: String,
}

impl TextEdit {
    /// Apply this edit forward to `rope`.
    pub fn apply_forward(&self, rope: &mut Rope) {
        let del_chars = self.deleted.chars().count();
        if del_chars > 0 {
            rope.remove(self.start..self.start + del_chars);
        }
        if !self.inserted.is_empty() {
            rope.insert(self.start, &self.inserted);
        }
    }

    /// Apply this edit in reverse to `rope`.
    pub fn apply_reverse(&self, rope: &mut Rope) {
        let ins_chars = self.inserted.chars().count();
        if ins_chars > 0 {
            rope.remove(self.start..self.start + ins_chars);
        }
        if !self.deleted.is_empty() {
            rope.insert(self.start, &self.deleted);
        }
    }
}

/// One undoable step (covering all active cursors).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    /// Edits in the exact order they were applied forward.
    pub edits: Vec<TextEdit>,
    /// Selection before the transaction.
    pub before: MultiSelection,
    /// Selection after the transaction.
    pub after: MultiSelection,
    /// Whether this transaction may coalesce with the next one.
    pub kind: EditKind,
}

/// Undo/redo stacks with exact dirty-state tracking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    undo: Vec<Transaction>,
    redo: Vec<Transaction>,
    /// Undo-stack length matching disk, or `None` if an edit diverged past it.
    saved_depth: Option<usize>,
    /// Explicit break requested (e.g., cursor moved or focus changed).
    coalesce_broken: bool,
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

impl History {
    /// Clean history matching the file on disk.
    pub fn new() -> Self {
        Self { undo: Vec::new(), redo: Vec::new(), saved_depth: Some(0), coalesce_broken: true }
    }

    /// Whether the buffer differs from the last saved/loaded state.
    pub fn is_dirty(&self) -> bool {
        self.saved_depth != Some(self.undo.len())
    }

    /// Mark the current undo depth as matching disk.
    pub fn mark_saved(&mut self) {
        self.saved_depth = Some(self.undo.len());
        self.coalesce_broken = true;
    }

    /// Prevent the next edit from coalescing into the previous undo step.
    pub fn break_coalesce(&mut self) {
        self.coalesce_broken = true;
    }

    /// Record a completed transaction, clearing the redo stack.
    pub fn push(&mut self, tx: Transaction) {
        if tx.edits.is_empty() {
            return;
        }
        self.redo.clear();
        if self.saved_depth.is_some_and(|d| d > self.undo.len()) {
            self.saved_depth = None;
        }
        let can_coalesce = !self.coalesce_broken
            && tx.kind != EditKind::Discrete
            && self.saved_depth != Some(self.undo.len())
            && self.undo.last().is_some_and(|prev| prev.kind == tx.kind && prev.after == tx.before);

        if can_coalesce && let Some(prev) = self.undo.last_mut() {
            prev.edits.extend(tx.edits);
            prev.after = tx.after;
            return;
        }

        self.undo.push(tx);
        self.coalesce_broken = false;
        if self.undo.len() > MAX_UNDO {
            let overflow = self.undo.len() - MAX_UNDO;
            self.undo.drain(0..overflow);
            self.saved_depth = self.saved_depth.and_then(|d| d.checked_sub(overflow));
        }
    }

    /// Undo the latest transaction on `rope`, returning the selection to restore.
    pub fn undo(&mut self, rope: &mut Rope) -> Option<MultiSelection> {
        let tx = self.undo.pop()?;
        for edit in tx.edits.iter().rev() {
            edit.apply_reverse(rope);
        }
        let restored = tx.before.clone();
        self.redo.push(tx);
        self.coalesce_broken = true;
        Some(restored)
    }

    /// Redo the latest undone transaction on `rope`, returning the selection to restore.
    pub fn redo(&mut self, rope: &mut Rope) -> Option<MultiSelection> {
        let tx = self.redo.pop()?;
        for edit in &tx.edits {
            edit.apply_forward(rope);
        }
        let restored = tx.after.clone();
        self.undo.push(tx);
        self.coalesce_broken = true;
        Some(restored)
    }
}
