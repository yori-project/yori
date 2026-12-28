//! What a pane draws, from libghostty-vt's render state: each frame a pane's
//! [`Frame`] is updated from its screen, copying the rows that changed, so the
//! UI shapes only those (client.md, Damage tracking). No winit or wgpu here, so
//! the row cache is unit tested without a window.
//!
//! The render state's dirty marks are conservative (every row is dirty
//! after the screen scrolls), so a dirty row's cells are compared with the
//! copy kept for its id, and only a row whose cells really changed gets a
//! new [`RowView::version`]. A [`RowCache`] then reshapes a row only when
//! its version is new to it.

use std::collections::HashMap;
use std::sync::Arc;
use yori_vt::{Cursor, Dirty, RenderState, Rgb, Row, RowId, Screen, Style, Width};

/// One cell as drawn: where its text is in its row's text, how wide it
/// is, its style and its resolved colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellView {
    /// Its text's first byte in [`RowView::text`].
    pub start: u32,
    /// Its text's length in bytes (0: a blank cell).
    pub len: u16,
    /// Its width.
    pub width: Width,
    /// Its attributes.
    pub style: Style,
    /// The text's colour with the palette applied; `None`: the default.
    pub fg: Option<Rgb>,
    /// The background with the palette applied; `None`: the default.
    pub bg: Option<Rgb>,
    /// Part of a hyperlink (OSC 8).
    pub hyperlink: bool,
}

/// One row of a pane's screen, copied out of the render state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowView {
    /// The render state's id for it.
    pub id: RowId,
    /// Every cell's text, one after the other.
    pub text: String,
    /// Its cells, one per column.
    pub cells: Vec<CellView>,
    /// Changes whenever its cells do; a cache keyed by id compares it.
    pub version: u64,
    /// The pane's own selection on this row: its first and last columns.
    /// Drawn over the shaped row, so it never makes the row shape again.
    pub selection: Option<(u16, u16)>,
    /// The terminal wrapped its line onto the row below.
    pub wraps: bool,
}

impl RowView {
    /// The text of cell `cell`.
    pub fn cell_text(&self, cell: &CellView) -> &str {
        let start = cell.start as usize;
        self.text.get(start..start + usize::from(cell.len)).unwrap_or("")
    }

    /// Whether its cells (not its id or version) are the same as `other`'s.
    fn same_cells(&self, other: &RowView) -> bool {
        self.cells == other.cells && self.text == other.text
    }
}

/// What a pane last drew of its screen: the viewport's rows, the cursor
/// and the colours, from its own render state.
pub struct Frame {
    state: Option<RenderState>,
    /// The viewport's rows, top to bottom.
    pub rows: Vec<Arc<RowView>>,
    /// The cursor.
    pub cursor: Cursor,
    /// The default colours and palette.
    pub colors: yori_vt::Colors,
    /// The viewport's size, `(cols, rows)`.
    pub size: (u16, u16),
    /// Rows the render state marked dirty in the last update.
    pub dirty_rows: usize,
    /// Rows whose cells changed in the last update (what must be shaped again).
    pub changed_rows: usize,
    /// Every row whose cells changed, since the pane was made.
    pub changed_total: u64,
    /// The program held the frame (synchronized output) at the last update.
    pub held: bool,
    /// Whether the alternate screen buffer was active at the last update.
    pub alt_screen: bool,
    /// Updates that found something new.
    pub updates: u64,
    next_version: u64,
    scratch: Vec<Arc<RowView>>,
}

impl Default for Frame {
    fn default() -> Self {
        Frame::new()
    }
}

impl Frame {
    /// Nothing drawn yet.
    pub fn new() -> Frame {
        Frame {
            state: RenderState::new().ok(),
            rows: Vec::new(),
            cursor: Cursor::default(),
            colors: yori_vt::Colors::default(),
            size: (0, 0),
            dirty_rows: 0,
            changed_rows: 0,
            changed_total: 0,
            held: false,
            alt_screen: false,
            updates: 0,
            next_version: 1,
            scratch: Vec::new(),
        }
    }

    /// Bring the frame up to date with `screen`: copy the rows that
    /// changed, keeping the rest. Whether anything drawn changed.
    pub fn update(&mut self, screen: &mut Screen) -> bool {
        self.dirty_rows = 0;
        self.changed_rows = 0;
        self.alt_screen = screen.alternate_screen();
        let held = screen.render_hold().is_some();
        let Some(mut state) = self.state.take() else { return false };
        let drew = self.update_from(&mut state, screen, held);
        self.state = Some(state);
        drew
    }

    /// [`Frame::update`] from the frame's own render `state`, the program
    /// holding the frame (`held`) or not.
    fn update_from(&mut self, state: &mut RenderState, screen: &mut Screen, held: bool) -> bool {
        if state.update(screen).is_err() {
            return false;
        }
        let dirty = state.dirty();
        // A change of the default or cursor colours alone (OSC 10, 11, 12)
        // marks nothing dirty: compared here, every update.
        let changed_look = self.take_look(held, state.cursor(), state.colors());
        if dirty == Dirty::Clean {
            if changed_look {
                self.updates += 1;
            }
            return changed_look;
        }
        self.size = state.size();
        let rows = self.copy_rows(state);
        state.frame_done();
        self.changed_total += self.changed_rows as u64;
        self.scratch = std::mem::replace(&mut self.rows, rows);
        self.scratch.clear();
        self.updates += 1;
        true
    }

    /// Keep whether the frame is held, the cursor and the colours: whether
    /// any of them changed.
    fn take_look(&mut self, held: bool, cursor: Cursor, colors: yori_vt::Colors) -> bool {
        let changed_look = self.held != held || cursor != self.cursor || colors != self.colors;
        self.held = held;
        self.cursor = cursor;
        self.colors = colors;
        changed_look
    }

    /// The rows of `state`, top to bottom: one not dirty kept as it was,
    /// and a dirty one's cells copied.
    fn copy_rows(&mut self, state: &mut RenderState) -> Vec<Arc<RowView>> {
        let previous: HashMap<RowId, Arc<RowView>> = self.rows.drain(..).map(|r| (r.id, r)).collect();
        let mut rows = std::mem::take(&mut self.scratch);
        rows.clear();
        let mut it = state.rows();
        while let Some(mut row) = it.next() {
            let id = row.id();
            let kept = previous.get(&id);
            if !row.is_dirty()
                && let Some(kept) = kept
            {
                rows.push(kept.clone());
                continue;
            }
            self.dirty_rows += 1;
            let view = row_view(&mut row, id);
            rows.push(self.versioned(kept, view));
        }
        rows
    }

    /// A dirty row's copy, `view`, as kept: the copy kept before (`kept`)
    /// when its cells are the same, else with a new version.
    fn versioned(&mut self, kept: Option<&Arc<RowView>>, mut view: RowView) -> Arc<RowView> {
        match kept {
            Some(kept) if kept.same_cells(&view) && kept.selection == view.selection && kept.wraps == view.wraps => {
                kept.clone()
            }
            // Only the selection or the wrap changed: the same version, so it isn't shaped again.
            Some(kept) if kept.same_cells(&view) => {
                view.version = kept.version;
                Arc::new(view)
            }
            _ => {
                view.version = self.next_version;
                self.next_version += 1;
                self.changed_rows += 1;
                Arc::new(view)
            }
        }
    }
}

/// A copy of `row`'s cells and text, not versioned yet.
fn row_view(row: &mut Row, id: RowId) -> RowView {
    let mut view = RowView {
        id,
        text: String::new(),
        cells: Vec::new(),
        version: 0,
        selection: row.selection(),
        wraps: row.wraps(),
    };
    let mut cells = row.cells();
    while let Some(cell) = cells.next() {
        let start = view.text.len() as u32;
        view.text.push_str(cell.text);
        let len = u16::try_from(view.text.len() - start as usize).unwrap_or(u16::MAX);
        view.cells.push(CellView {
            start,
            len,
            width: cell.width,
            style: cell.style,
            fg: cell.fg,
            bg: cell.bg,
            hyperlink: cell.hyperlink,
        });
    }
    view
}

/// Shaped rows, kept by row id: a row is shaped again only when its
/// version is new (generic over what shaping makes, so the model tests it).
pub struct RowCache<T> {
    rows: HashMap<RowId, (u64, T)>,
    /// Rows shaped since the cache was made (or last cleared).
    pub shaped: u64,
}

impl<T> Default for RowCache<T> {
    fn default() -> Self {
        RowCache { rows: HashMap::new(), shaped: 0 }
    }
}

impl<T> RowCache<T> {
    /// What `row` shapes into: from the cache, or `shape`d now.
    pub fn get(&mut self, row: &RowView, shape: impl FnOnce(&RowView) -> T) -> &T {
        let fresh = self.rows.get(&row.id).is_none_or(|(version, _)| *version != row.version);
        if fresh {
            self.shaped += 1;
            self.rows.insert(row.id, (row.version, shape(row)));
        }
        &self.rows[&row.id].1
    }

    /// As [`RowCache::get`], shaping again a cached row that `stale` says
    /// needs it (one drawn with something only provisional).
    pub fn get_unless(&mut self, row: &RowView, stale: impl Fn(&T) -> bool, shape: impl FnOnce(&RowView) -> T) -> &T {
        if self.rows.get(&row.id).is_some_and(|(version, t)| *version == row.version && stale(t)) {
            self.rows.remove(&row.id);
        }
        self.get(row, shape)
    }

    /// The shaped row for `row`, if it's in the cache and current.
    pub fn peek(&self, row: &RowView) -> Option<&T> {
        self.rows.get(&row.id).filter(|(v, _)| *v == row.version).map(|(_, t)| t)
    }

    /// Keep only the rows still on screen, so the cache stays the size of
    /// the viewport.
    pub fn retain(&mut self, rows: &[Arc<RowView>]) {
        if self.rows.len() <= rows.len() {
            return;
        }
        let keep: std::collections::HashSet<RowId> = rows.iter().map(|r| r.id).collect();
        self.rows.retain(|id, _| keep.contains(id));
    }

    /// Shape everything again (the font or the cell changed).
    pub fn clear(&mut self) {
        self.rows.clear();
    }

    /// How many rows are kept.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether none are.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// A size or a place in cells: `(columns, rows)`.
type ColsRows = (u16, u16);

/// Which part of a terminal of `terminal` cells a pane of `pane` cells
/// shows, as `(first column, first row)`: all of a screen that fits; of a
/// bigger one, the part that follows the cursor, as `yori attach` crops; a
/// smaller one from the top left.
pub fn crop(terminal: ColsRows, pane: ColsRows, cursor: ColsRows) -> ColsRows {
    let follow = |size: u16, room: u16, at: u16| {
        if size <= room { 0 } else { (at.saturating_add(1)).saturating_sub(room).min(size - room) }
    };
    (follow(terminal.0, pane.0, cursor.0), follow(terminal.1, pane.1, cursor.1))
}

#[cfg(test)]
mod tests;
