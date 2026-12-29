//! Drawing a pane's terminal from its shaped rows: backgrounds, glyphs on
//! their cells, box drawing as shapes, every style's lines and the cursor
//! in its look. Its own module as the drawing, apart from preparing it.

use super::grid::Grid;
use super::ink::{Ink, resolve, rgba};
use super::{Line, find, link_mark};
use crate::model::layout::Rect;
use crate::model::pane::SeenPane;
use crate::model::predict;
use crate::model::render::RowView;
use crate::model::theme::Rgba;
use crate::ui::boxdraw;
use crate::ui::scene::{Item, Look, Scene};
use crate::ui::text::Fonts;
use yori_vt::{CursorShape, Underline, Width};

/// What drawing a terminal left for the rest of the window.
pub struct Drawn {
    /// The cursor's cell, where one is drawn (the input method's candidate
    /// window goes there).
    pub cursor: Option<Rect>,
}

/// How the cursor is drawn now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorLook {
    /// Not at all (hidden, or the off half of a blink).
    Off,
    /// As the program shaped it: the window has focus (in every pane,
    /// whoever drives).
    Solid,
    /// An outline of the cell: the window doesn't have the keyboard.
    Hollow,
}

/// Two copies of one terminal can have different focus and backgrounds.
pub struct Viewport {
    /// The card's inside, padding taken off.
    pub inner: Rect,
    /// The cursor of this copy.
    pub cursor: CursorLook,
    /// The card interior below the bar, before padding collapses the cells.
    pub background: Rect,
    /// Present when a layout supplies this copy's own background.
    pub program_opacity: Option<f32>,
}

/// Draw `pane`'s terminal in its viewport.
pub fn draw(s: &mut Scene, pane: &SeenPane, view: Viewport, look: &Look, fonts: &Fonts) -> Drawn {
    let opacity = view.program_opacity.unwrap_or(1.);
    let Viewport { inner, cursor: cursor_look, .. } = view;
    let theme = look.theme;
    let (cell_w, cell_h) = look.cell;
    let mut drawn = Drawn { cursor: None };
    let colors = &pane.frame.colors;
    let fg = rgba(colors.foreground);
    draw_background(s, pane, &view, look);
    let resolve = |ink: Ink, alpha: f32| resolve(colors, ink, alpha);
    let Some(cache) = look.terminals.rows.get(&(pane.attachment(), fonts.set_id())) else { return drawn };
    let grid = Grid::new(pane, inner, look, fonts);
    let Grid { lift, lines, cols: max_cols, rows: max_rows, left, top, .. } = grid;
    // The cells shown: no glyph's ink goes outside them.
    let area = Rect::new(inner.x, inner.y, max_cols as f32 * cell_w, max_rows as f32 * cell_h);
    let visible = |col: u16| (col as usize) >= left && (col as usize) < left + max_cols;
    let x_of = |col: u16| grid.x_of(col);
    let rows: Vec<&RowView> = pane.frame.rows.iter().skip(top).take(max_rows).map(|r| r.as_ref()).collect();
    // Its predicted cells' rows, drawn in place of the frame's.
    let predicted = look.terminals.predicted.get(&(pane.attachment(), fonts.set_id())).filter(|_| pane.predict.shows());
    let shaped_for =
        |index: usize, row: &RowView| predicted.and_then(|p| p.row(index, row)).or_else(|| cache.peek(row));
    for (r, row) in rows.iter().enumerate() {
        let Some(shaped) = shaped_for(top + r, row) else { continue };
        let y = inner.y + r as f32 * cell_h;
        let baseline = y + lift;
        for &(c0, c1, ink) in &shaped.backgrounds {
            let (a, b) = ((c0 as usize).max(left), (c1 as usize).min(left + max_cols));
            if a < b {
                s.rect(Rect::new(x_of(a as u16), y, (b - a) as f32 * cell_w, cell_h), resolve(ink, opacity), 0.0);
            }
        }
        // The pane's own selection, behind the text.
        if let Some((c0, c1)) = row.selection {
            let (a, b) = ((c0 as usize).max(left), (c1 as usize + 1).min(left + max_cols));
            if a < b {
                s.rect(Rect::new(x_of(a as u16), y, (b - a) as f32 * cell_w, cell_h), theme.look.selection, 0.0);
            }
        }
        find::light_row(s, &grid, pane, top + r, theme.ui.accent);
        for &(col, cells, c, ink, alpha) in &shaped.shapes {
            if visible(col) {
                boxdraw::draw(s, c, Rect::new(x_of(col), y, f32::from(cells) * cell_w, cell_h), resolve(ink, alpha));
            }
        }
        for g in &shaped.glyphs {
            if visible(g.col) {
                s.items.push(Item::Glyph {
                    x: x_of(g.col) + g.dx,
                    baseline: baseline + g.dy,
                    font: g.font,
                    glyph: g.id,
                    size: g.size,
                    colour: resolve(g.ink, g.alpha),
                    clip: if fonts.set_id() == 0 {
                        Some(area)
                    } else {
                        super::super::scene::clip(Rect::new(x_of(g.col), y, f32::from(g.cells) * cell_w, cell_h), area)
                    },
                });
            }
        }
        for d in &shaped.lines {
            let (a, b) = ((d.cols.0 as usize).max(left), (d.cols.1 as usize).min(left + max_cols));
            if a >= b {
                continue;
            }
            let (x0, x1) = (x_of(a as u16), x_of(a as u16) + (b - a) as f32 * cell_w);
            decorate(s, d.line, x0, x1, y, baseline, cell_h, lines, resolve(d.ink, d.alpha));
        }
        if !shaped.glyphs.is_empty() || !shaped.shapes.is_empty() || !shaped.backgrounds.is_empty() {
            s.rows_drawn += 1;
        }
    }
    if let Some(link) = look.link.filter(|l| l.pane == pane.id) {
        link_mark::underline_link(s, pane, &grid, link);
    }
    let overlay = predicted.map(|_| pane.predict.overlay(&pane.frame)).unwrap_or_default();
    // A guess not confirmed within a moment: a 1 px line under it in the
    // muted colour.
    let now = std::time::Instant::now();
    for c in overlay.cells.iter().filter(|c| c.text.is_some() && now.duration_since(c.at) >= predict::MARK_AFTER) {
        let (col, row) = (usize::from(c.col), usize::from(c.row));
        if row < top || row >= top + max_rows || col < left || col >= left + max_cols {
            continue;
        }
        let y = inner.y + (row - top) as f32 * cell_h;
        let under = (y + lift + lines.underline).min(y + cell_h - 1.0).round();
        s.rect(Rect::new(x_of(c.col), under, cell_w, 1.0), theme.ui.muted, 0.0);
    }

    // The cursor: after the last predicted character, while there is one.
    let mut c = pane.frame.cursor;
    if let Some(at) = overlay.cursor {
        c.position = Some(at);
        c.on_wide_tail = false;
    }
    let Some((ccol, crow)) = c.position else { return drawn };
    let (mut ccol, crow) = (usize::from(ccol), usize::from(crow));
    let row = pane.frame.rows.get(crow);
    let mut cells = 1;
    if c.on_wide_tail && ccol > 0 {
        ccol -= 1;
        cells = 2;
    } else if row.and_then(|r| r.cells.get(ccol)).is_some_and(|cell| cell.width == Width::Wide) {
        cells = 2;
    }
    if crow < top || crow >= top + max_rows || ccol < left || ccol >= left + max_cols {
        return drawn;
    }
    let at = Rect::new(x_of(ccol as u16), inner.y + (crow - top) as f32 * cell_h, cells as f32 * cell_w, cell_h);
    drawn.cursor = Some(at);
    if !c.visible || !pane.status.takes_keys() || cursor_look == CursorLook::Off {
        return drawn;
    }
    let colour = colors.cursor.map(rgba).unwrap_or(fg);
    let thin = (cell_w / 8.0).round().max(1.0);
    let shape = if cursor_look == CursorLook::Hollow { CursorShape::BlockHollow } else { c.shape };
    match shape {
        CursorShape::Block => {
            s.rect(at, colour, 0.0);
            // What's under it, in the cursor's text colour.
            let under = theme.look.cursor_text;
            if let Some(shaped) = row.and_then(|r| shaped_for(crow, r)) {
                let baseline = at.y + lift;
                for g in shaped.glyphs.iter().filter(|g| usize::from(g.col) == ccol) {
                    s.items.push(Item::Glyph {
                        x: at.x + g.dx,
                        baseline: baseline + g.dy,
                        font: g.font,
                        glyph: g.id,
                        size: g.size,
                        colour: under,
                        clip: if fonts.set_id() == 0 { Some(area) } else { super::super::scene::clip(at, area) },
                    });
                }
                for &(_, cells, ch, _, _) in shaped.shapes.iter().filter(|sh| usize::from(sh.0) == ccol) {
                    boxdraw::draw(s, ch, Rect::new(at.x, at.y, f32::from(cells) * cell_w, cell_h), under);
                }
            }
        }
        CursorShape::BlockHollow => s.boxed(at, Rgba::default(), colour, 1.0, 0.0),
        CursorShape::Bar => s.rect(Rect::new(at.x, at.y, thin.max(2.0), at.h), colour, 0.0),
        CursorShape::Underline => {
            s.rect(Rect::new(at.x, at.bottom() - thin.max(2.0), at.w, thin.max(2.0)), colour, 0.0)
        }
    }
    drawn
}

/// Only an explicit program colour travels with the shared screen. Each
/// copy keeps its own theme or picture when the screen uses its default.
fn draw_background(s: &mut Scene, pane: &SeenPane, view: &Viewport, look: &Look) {
    let area = view.background;
    if pane.frame.size == (0, 0) || area.w <= 0. || area.h <= 0. {
        return;
    }
    let colors = &look.theme.look;
    let default =
        (view.program_opacity.is_none() && colors.background != look.theme.ui.pane).then_some(colors.background);
    if look.dressed.is_some() {
        s.read_area(view.inner, colors.foreground, default);
    }
    let actual = pane.frame.colors.background;
    let fill = if pane.default_background() == Some(actual) {
        default
    } else {
        let color = rgba(actual);
        (view.program_opacity.is_some() || color != look.theme.ui.pane)
            .then_some(color.with_alpha(view.program_opacity.unwrap_or(1.)))
    };
    if let Some(color) = fill {
        s.rect(area, color, 0.);
    }
}

/// Draw one line along a row: an underline in its style, a strikethrough,
/// or an overline.
#[allow(clippy::too_many_arguments)] // a line: which, where along the row, and how it looks
pub(super) fn decorate(
    s: &mut Scene,
    line: Line,
    x0: f32,
    x1: f32,
    top: f32,
    baseline: f32,
    cell_h: f32,
    lines: crate::ui::text::Lines,
    colour: Rgba,
) {
    let t = lines.thickness;
    // The underline sits below the baseline, inside the cell.
    let under = (baseline + lines.underline).min(top + cell_h - t);
    let bar = |s: &mut Scene, x: f32, y: f32, w: f32| s.rect(Rect::new(x, y, w, t), colour, 0.0);
    match line {
        Line::Under(Underline::Single) => bar(s, x0, under, x1 - x0),
        Line::Under(Underline::Double) => {
            let y = under.min(top + cell_h - 3.0 * t);
            bar(s, x0, y, x1 - x0);
            bar(s, x0, y + 2.0 * t, x1 - x0);
        }
        Line::Under(Underline::Curly) => {
            let amplitude = t.max(1.0);
            let y = under.min(top + cell_h - amplitude - t);
            let step = 2.0;
            let mut x = x0;
            let wave = |x: f32| y + amplitude * ((x - x0) * std::f32::consts::PI / 4.0).sin();
            while x < x1 {
                let next = (x + step).min(x1);
                s.line((x, wave(x)), (next, wave(next)), t, colour);
                x = next;
            }
        }
        Line::Under(Underline::Dotted) => {
            let mut x = x0;
            while x < x1 {
                bar(s, x, under, t.min(x1 - x));
                x += 2.0 * t;
            }
        }
        Line::Under(Underline::Dashed) => {
            let (dash, gap) = (3.0 * t, 2.0 * t);
            let mut x = x0;
            while x < x1 {
                s.rect(Rect::new(x, under, dash.min(x1 - x), t), colour, 0.0);
                x += dash + gap;
            }
        }
        Line::Under(Underline::None) => {}
        Line::Strike => bar(s, x0, (baseline + lines.strikeout).round(), x1 - x0),
        Line::Over => bar(s, x0, top, x1 - x0),
    }
}
