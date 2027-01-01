//! A pane's terminal, drawn from libghostty-vt's render state: each frame the
//! shown panes' frames are brought up to date ([`Terminals::prepare`]), and
//! only rows whose cells changed are shaped again, cached by row id
//! ([`RowCache`]). Drawing then places every glyph on its cell, never where the
//! shaper's advance would put it, so the grid stays exact whatever the font:
//! one shaped run per row and font (a style change of bold or italic, or a
//! fallback font), wide characters across their two cells and scaled down if
//! they'd spill, box drawing and blocks as shapes ([`super::boxdraw`]), and
//! every style: bold, italic, faint, inverse, invisible, strikethrough,
//! overline, the five underlines in their own colour; a link has a single
//! underline only while the pointer marks it. A pane's predicted
//! characters (`model::predict`) are drawn in rows of their
//! own, each its frame's row with those cells put in, shaped once per
//! change and drawn in its place; the frame's own rows are never changed.

use super::text::{FontId, Fonts};
use crate::model::layout::PaneId;
use crate::model::pane::{Pane, SeenPane};
use crate::model::predict;
use crate::model::render::{CellView, RowCache, RowView};
use crate::model::workspace::Workspace;
use std::collections::{BTreeSet, HashMap};
use yori_vt::{RowId, Underline, Width};

mod draw;
pub(in crate::ui) mod find;
mod grid;
mod ink;
mod link_mark;
mod shape;

use draw::decorate;
pub use draw::{CursorLook, Drawn, Viewport, draw};
use ink::Ink;
use shape::shape;

/// One glyph of a shaped row, relative to its row: the cell it is in.
#[derive(Clone, Copy, Debug)]
struct Glyph {
    cells: u16,
    col: u16,
    font: FontId,
    id: u16,
    size: f32,
    /// From the cell's left edge, and from the baseline.
    dx: f32,
    dy: f32,
    ink: Ink,
    alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    Under(Underline),
    Strike,
    Over,
}

/// A line along cells `cols.0..cols.1`.
#[derive(Clone, Copy, Debug)]
struct Deco {
    cols: (u16, u16),
    line: Line,
    ink: Ink,
    alpha: f32,
}

/// One row, shaped.
#[derive(Debug, Default)]
pub struct ShapedRow {
    /// Backgrounds other than the default: columns and colour.
    backgrounds: Vec<(u16, u16, Ink)>,
    glyphs: Vec<Glyph>,
    /// Box drawing and blocks: column, cells, character, ink, alpha.
    shapes: Vec<(u16, u16, char, Ink, f32)>,
    lines: Vec<Deco>,
    /// Cells drawn with the missing-glyph box: no font has them.
    pub missing: u32,
    /// Fonts its glyphs are in.
    fonts: Vec<FontId>,
    /// Some character's font wasn't known yet (the box for now): shaped again later.
    provisional: bool,
}

/// What shaping needs to know besides the row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// The cell.
    pub cell: (f32, f32),
    /// The font size.
    pub size: f32,
    /// The fonts' ([`Fonts::generation`]).
    pub fonts: u64,
}

/// A pane's rows with its predicted cells put in, shaped.
struct Predicted {
    /// The predictor's generation they were made at.
    generation: u64,
    /// Each row with a predicted cell: its index in the frame, the id and
    /// version of the frame's row it was made from, and the row shaped.
    rows: Vec<(usize, RowId, u64, ShapedRow)>,
}

impl Predicted {
    /// The shaped row to draw for the frame's row `index`, `row`, if it has
    /// predicted cells.
    fn row(&self, index: usize, row: &RowView) -> Option<&ShapedRow> {
        self.rows.iter().find(|(i, id, v, _)| *i == index && *id == row.id && *v == row.version).map(|r| &r.3)
    }

    /// Whether they still fit `pane`.
    fn fits(&self, pane: &Pane) -> bool {
        self.generation == pane.predict.generation()
            && self.rows.iter().all(|(i, id, v, shaped)| {
                !shaped.provisional && pane.frame.rows.get(*i).is_some_and(|r| r.id == *id && r.version == *v)
            })
    }
}

/// `row` with `cells` (the predicted ones on it) put in: each character in
/// the look of the cell before it (as the program draws what's typed
/// after it), a Backspace's blank in the cell's own.
fn predicted_row(row: &RowView, cells: &[predict::Cell]) -> RowView {
    let mut out = RowView {
        id: row.id,
        text: String::new(),
        cells: Vec::new(),
        version: row.version,
        selection: None,
        wraps: row.wraps,
    };
    for (col, cell) in row.cells.iter().enumerate() {
        let start = out.text.len() as u32;
        let guess = cells.iter().rev().find(|c| usize::from(c.col) == col);
        match guess {
            Some(g) => {
                let like = col.checked_sub(1).and_then(|c| out.cells.get(c).copied()).unwrap_or(*cell);
                let (len, like) = match g.text {
                    Some(ch) => {
                        out.text.push(ch);
                        (ch.len_utf8() as u16, like)
                    }
                    None => (0, *cell),
                };
                out.cells.push(CellView { start, len, width: Width::Narrow, hyperlink: false, ..like });
            }
            None => {
                out.text.push_str(row.cell_text(cell));
                out.cells.push(CellView { start, len: (out.text.len() as u32 - start) as u16, ..*cell });
            }
        }
    }
    out
}

/// Every pane's shaped rows.
#[derive(Default)]
pub struct Terminals {
    rows: HashMap<(PaneId, u64), RowCache<ShapedRow>>,
    /// Each pane's rows with its predicted cells, while it has any.
    predicted: HashMap<(PaneId, u64), Predicted>,
    metrics: Option<Metrics>,
    /// Rows shaped in the last [`Terminals::prepare`].
    pub shaped_last: u64,
    /// Rows shaped since launch.
    pub shaped_total: u64,
    /// Frames that drew a driving pane at a size its screen wasn't at.
    pub torn: u64,
}

/// What preparing found.
#[derive(Debug, Default)]
pub struct Prepared {
    /// Anything shown changed.
    pub changed: bool,
    /// Panes whose program holds the frame (synchronized output), and since when.
    pub holds: Vec<std::time::Instant>,
    /// A row was drawn without a character for now (its font not found
    /// yet): draw again soon, when it is.
    pub provisional: bool,
}

/// Every crop follows the same cursor, so the ranges overlap and their
/// union is contiguous. A pane id alone cannot identify a copy's rectangle.
fn visible_rows(w: &Workspace, base: Metrics) -> HashMap<(PaneId, u64), (std::ops::Range<usize>, Metrics)> {
    let mut shown = HashMap::new();
    let Some(g) = w.win().geometry else { return shown };
    for (id, rect, node) in w.pane_copies() {
        let Some(pane) = w.panes.get(&id) else { continue };
        let geometry = g.at_node(w.win(), &node);
        let seen = pane.seen_in(id, geometry.cells(rect));
        let top = usize::from(seen.crop().1);
        let bottom = top + usize::from(seen.cells.rows);
        let set = w.win().node_sizes.as_ref().and_then(|m| m.get(&node)?.font);
        let key = (pane.id, set.map_or(0, |s| s.id));
        let metrics = set.map_or(base, |s| Metrics { cell: s.cell, size: s.size, ..base });
        let (rows, _) = shown.entry(key).or_insert((top..bottom, metrics));
        rows.start = rows.start.min(top);
        rows.end = rows.end.max(bottom);
    }
    shown
}

impl Terminals {
    pub(in crate::ui) fn retain_sets(&mut self, keep: &std::collections::HashSet<u64>) {
        let live = |id: &u64| *id == 0 || keep.contains(id);
        self.rows.retain(|(_, set), _| live(set));
        self.predicted.retain(|(_, set), _| live(set));
    }
    /// Bring the shown panes' frames up to date with their screens and
    /// shape the rows that changed. Panes of tabs not shown aren't touched:
    /// they keep feeding their screens and draw nothing.
    pub fn prepare(&mut self, w: &mut Workspace, fonts: &mut Fonts, metrics: Metrics) -> Prepared {
        if self.metrics != Some(metrics) {
            // A new font size or cell, or characters drawn in other fonts:
            // every row is shaped again.
            for cache in self.rows.values_mut() {
                cache.clear();
            }
            self.predicted.clear();
            self.metrics = Some(metrics);
        }
        let shown = visible_rows(w, metrics);
        self.rows.retain(|(p, _), _| w.panes.contains_key(p));
        self.predicted.retain(|(p, _), _| w.panes.get(p).is_some_and(|p| p.predict.shows()));
        let mut out = Prepared::default();
        let before = self.shaped_total;
        fonts.begin_frame();
        for ((id, set), (rows, metrics)) in shown {
            let _guard = fonts.enter(set);
            let Some(pane) = w.panes.get_mut(&id) else { continue };
            if let Some(since) = pane.screen.render_hold() {
                out.holds.push(since);
            }
            out.changed |= pane.frame.update(&mut pane.screen);
            if pane.sizes_it() && pane.status.takes_keys() && pane.frame.size != (pane.cells.cols, pane.cells.rows) {
                self.torn += 1;
            }
            let cache = self.rows.entry((id, set)).or_default();
            let shaped = cache.shaped;
            for row in pane.frame.rows.iter().skip(rows.start).take(rows.len()) {
                let shaped = cache.get_unless(row, |s| s.provisional, |r| shape(r, fonts, metrics));
                out.provisional |= shaped.provisional;
            }
            cache.retain(&pane.frame.rows);
            self.shaped_total += cache.shaped - shaped;
            out.provisional |= self.predict(id, w, fonts, metrics);
        }
        self.shaped_last = self.shaped_total - before;
        out
    }

    /// Shape the predicted cells of `id`, in rows of their own: again only
    /// when they or the rows under them change. Whether any is in a font that
    /// stands in for one not found yet.
    fn predict(&mut self, id: PaneId, w: &Workspace, fonts: &mut Fonts, metrics: Metrics) -> bool {
        let Some(pane) = w.panes.get(&id).filter(|pane| pane.predict.shows()) else { return false };
        if self.predicted.get(&(id, fonts.set_id())).is_some_and(|p| p.fits(pane)) {
            return false;
        }
        let overlay = pane.predict.overlay(&pane.frame);
        let on_row = |i: usize| overlay.cells.iter().filter(move |c| usize::from(c.row) == i).copied();
        let indices: BTreeSet<usize> = overlay.cells.iter().map(|c| usize::from(c.row)).collect();
        let mut rows = Vec::new();
        for i in indices {
            let Some(row) = pane.frame.rows.get(i) else { continue };
            let cells: Vec<predict::Cell> = on_row(i).collect();
            rows.push((i, row.id, row.version, shape(&predicted_row(row, &cells), fonts, metrics)));
        }
        self.shaped_total += rows.len() as u64;
        let provisional = rows.iter().any(|(.., shaped)| shaped.provisional);
        self.predicted.insert((id, fonts.set_id()), Predicted { generation: pane.predict.generation(), rows });
        provisional
    }

    /// The fonts the rows `pane` drew are in, and how many of its cells no font has.
    pub fn fonts_of(&self, pane: &SeenPane, set: u64) -> (Vec<FontId>, u32) {
        let Some(cache) = self.rows.get(&(pane.attachment(), set)) else {
            return (Vec::new(), 0);
        };
        let mut fonts = Vec::new();
        let mut missing = 0;
        for row in &pane.frame.rows {
            if let Some(shaped) = cache.peek(row) {
                fonts.extend(&shaped.fonts);
                missing += shaped.missing;
            }
        }
        fonts.sort();
        fonts.dedup();
        (fonts, missing)
    }
}

#[cfg(test)]
mod tests;
