//! Multi-cursor selection algebra: a non-empty, sorted, non-overlapping list of
//! cursor ranges in character offsets, with one marked primary.

/// One cursor or selection range in character offsets of the buffer.
/// `anchor` is where the selection started; `head` is where the caret sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorRange {
    /// Stationary end of a selection (equal to `head` for a bare caret).
    pub anchor: usize,
    /// Moving end where the caret is drawn.
    pub head: usize,
    /// Remembered visual column for vertical arrow movement across short lines.
    pub preferred_col: Option<usize>,
}

impl CursorRange {
    /// A bare caret at `pos`.
    pub fn caret(pos: usize) -> Self {
        Self { anchor: pos, head: pos, preferred_col: None }
    }

    /// A selection from `anchor` to `head`.
    pub fn new(anchor: usize, head: usize) -> Self {
        Self { anchor, head, preferred_col: None }
    }

    /// Earlier character offset.
    pub fn start(&self) -> usize {
        self.anchor.min(self.head)
    }

    /// Later character offset.
    pub fn end(&self) -> usize {
        self.anchor.max(self.head)
    }

    /// Whether no characters are selected.
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// Whether `self` and `other` overlap (or are identical bare carets).
    /// Assumes `self.start() <= other.start()`.
    fn overlaps(&self, other: &Self) -> bool {
        if self.is_empty() && other.is_empty() {
            return self.head == other.head;
        }
        other.start() < self.end() || (self.is_empty() && self.head == other.start())
    }

    /// Merge two overlapping ranges, keeping the direction of `preferred`.
    fn merge(&self, other: &Self, prefer_other: bool) -> Self {
        let start = self.start().min(other.start());
        let end = self.end().max(other.end());
        let forward = if prefer_other { other.head >= other.anchor } else { self.head >= self.anchor };
        if forward { Self::new(start, end) } else { Self::new(end, start) }
    }
}

/// One or more cursors/selections, always non-empty, sorted ascending by
/// `start()`, and non-overlapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiSelection {
    ranges: Vec<CursorRange>,
    primary: usize,
}

impl MultiSelection {
    /// A single bare caret at `pos`.
    pub fn caret(pos: usize) -> Self {
        Self { ranges: vec![CursorRange::caret(pos)], primary: 0 }
    }

    /// A single range.
    pub fn single(range: CursorRange) -> Self {
        Self { ranges: vec![range], primary: 0 }
    }

    /// Construct from ranges and primary index, normalizing invariants.
    pub fn from_ranges(ranges: Vec<CursorRange>, primary: usize) -> Self {
        if ranges.is_empty() {
            return Self::caret(0);
        }
        let primary = primary.min(ranges.len() - 1);
        let mut sel = Self { ranges, primary };
        sel.normalize();
        sel
    }

    /// All cursor ranges, sorted ascending and non-overlapping.
    pub fn ranges(&self) -> &[CursorRange] {
        &self.ranges
    }

    /// Index of the primary cursor in [`Self::ranges`].
    pub fn primary_index(&self) -> usize {
        self.primary
    }

    /// The primary cursor range.
    pub fn primary(&self) -> CursorRange {
        self.ranges[self.primary]
    }

    /// Mutable access to the primary cursor range without re-normalizing
    /// (call [`Self::normalize`] if endpoints may now overlap another cursor).
    pub fn primary_mut(&mut self) -> &mut CursorRange {
        &mut self.ranges[self.primary]
    }

    /// Whether more than one cursor is active.
    pub fn is_multi(&self) -> bool {
        self.ranges.len() > 1
    }

    /// Whether any cursor has a non-empty selection.
    pub fn has_selection(&self) -> bool {
        self.ranges.iter().any(|r| !r.is_empty())
    }

    /// Collapse all cursors down to the primary cursor (Escape).
    pub fn collapse_to_primary(&mut self) {
        let p = self.primary();
        self.ranges.clear();
        self.ranges.push(p);
        self.primary = 0;
    }

    /// Add `range`, making it the primary cursor, and merge any overlaps.
    pub fn add(&mut self, range: CursorRange) {
        self.primary = self.ranges.len();
        self.ranges.push(range);
        self.normalize();
    }

    /// `Alt/Option+Click` at `pos`: remove an existing cursor there if more than
    /// one exists, otherwise add a bare caret at `pos`.
    pub fn toggle_caret(&mut self, pos: usize) {
        if self.ranges.len() > 1
            && let Some(idx) = self.ranges.iter().position(|r| r.head == pos || (r.start() <= pos && pos < r.end()))
        {
            self.ranges.remove(idx);
            if self.primary >= self.ranges.len() {
                self.primary = self.ranges.len() - 1;
            } else if idx < self.primary {
                self.primary -= 1;
            }
            return;
        }
        self.add(CursorRange::caret(pos));
    }

    /// Apply `f` to every cursor range, then re-sort and merge overlaps.
    pub fn map_each(&mut self, mut f: impl FnMut(CursorRange) -> CursorRange) {
        for r in &mut self.ranges {
            *r = f(*r);
        }
        self.normalize();
    }

    /// Clamp all offsets to `max_chars` and re-normalize.
    pub fn clamp(&mut self, max_chars: usize) {
        for r in &mut self.ranges {
            r.anchor = r.anchor.min(max_chars);
            r.head = r.head.min(max_chars);
        }
        self.normalize();
    }

    /// Sort ranges by `(start, end)` and merge any overlapping ranges while
    /// keeping `primary` attached to whichever range held the old primary.
    pub fn normalize(&mut self) {
        if self.ranges.is_empty() {
            self.ranges.push(CursorRange::caret(0));
            self.primary = 0;
            return;
        }
        let mut tagged: Vec<(CursorRange, bool)> =
            self.ranges.drain(..).enumerate().map(|(i, r)| (r, i == self.primary)).collect();
        tagged.sort_by_key(|(r, _)| (r.start(), r.end()));

        let mut merged: Vec<(CursorRange, bool)> = Vec::with_capacity(tagged.len());
        for (range, is_primary) in tagged {
            if let Some((last, last_primary)) = merged.last_mut()
                && last.overlaps(&range)
            {
                *last = last.merge(&range, is_primary);
                *last_primary |= is_primary;
                continue;
            }
            merged.push((range, is_primary));
        }

        self.primary = merged.iter().position(|(_, p)| *p).unwrap_or(0);
        self.ranges = merged.into_iter().map(|(r, _)| r).collect();
    }
}
