//! Shaping one row of a terminal: one run per row and font, each glyph
//! kept with its cell so drawing places it there. Its own module as the
//! work cached by row id, apart from drawing.

use super::ink::{Ink, inks};
use super::{Deco, Glyph, Line, Metrics, ShapedRow};
use crate::model::render::RowView;
use crate::ui::boxdraw;
use crate::ui::text::{FontId, Fonts, is_emoji};
use yori_vt::{Color, Underline, Width};

/// Shape one row.
pub(super) fn shape(row: &RowView, fonts: &mut Fonts, m: Metrics) -> ShapedRow {
    let mut out = ShapedRow::default();
    let deferred = fonts.deferred();
    let (cell_w, _) = m.cell;
    // A run of cells in one font: its text, and each cell's first byte,
    // column, width in cells, ink and alpha.
    struct Run {
        font: FontId,
        text: String,
        cells: Vec<(u32, u16, u16, Ink, f32)>,
    }
    let mut run: Option<Run> = None;
    let finish = |run: Run, out: &mut ShapedRow, fonts: &mut Fonts| {
        let glyphs = fonts.shape_run(run.font, m.size, &run.text);
        let centre_glyphs = fonts.set_id() != 0 || !fonts.is_mono(run.font);
        if !out.fonts.contains(&run.font) {
            out.fonts.push(run.font);
        }
        // Group the glyphs by the cell their cluster is in.
        let mut by_cell: Vec<Vec<crate::ui::text::RunGlyph>> = vec![Vec::new(); run.cells.len()];
        for g in glyphs {
            let i = run.cells.partition_point(|c| c.0 <= g.cluster).saturating_sub(1);
            by_cell[i].push(g);
        }
        for ((_, col, cells, ink, alpha), glyphs) in run.cells.iter().zip(by_cell) {
            let room = f32::from(*cells) * cell_w;
            let (scale, centre) = if fonts.set_id() != 0 {
                fonts.fit_cluster(run.font, &glyphs, m.size, room)
            } else {
                let advance: f32 = glyphs.iter().map(|g| g.advance).sum();
                let scale = if advance > room + 0.5 { room / advance } else { 1. };
                let centre = if *cells > 1 || centre_glyphs { ((room - advance * scale) / 2.).max(0.) } else { 0. };
                (scale, centre)
            };
            let mut pen = 0.0;
            for g in glyphs {
                if g.id == 0 {
                    out.missing += 1;
                }
                out.glyphs.push(Glyph {
                    col: *col,
                    cells: *cells,
                    font: run.font,
                    id: g.id,
                    size: m.size * scale,
                    dx: centre + (pen + g.dx) * scale,
                    dy: g.dy * scale,
                    ink: *ink,
                    alpha: *alpha,
                });
                pen += g.advance;
            }
        }
    };
    for (col, cell) in row.cells.iter().enumerate() {
        let col = col as u16;
        if matches!(cell.width, Width::SpacerTail | Width::SpacerHead) {
            continue;
        }
        let cells: u16 = if cell.width == Width::Wide { 2 } else { 1 };
        let style = cell.style;
        let (fg, bg) = inks(cell);
        let alpha = if style.faint { 0.5 } else { 1.0 };
        if bg != Ink::Bg {
            match out.backgrounds.last_mut() {
                Some((_, end, ink)) if *end == col && *ink == bg => *end = col + cells,
                _ => out.backgrounds.push((col, col + cells, bg)),
            }
        }
        if style.invisible {
            continue;
        }
        let mut deco = |line: Line, ink: Ink| match out.lines.last_mut() {
            Some(d) if d.cols.1 == col && d.line == line && d.ink == ink && d.alpha == alpha => d.cols.1 = col + cells,
            _ => out.lines.push(Deco { cols: (col, col + cells), line, ink, alpha }),
        };
        if style.underline != Underline::None {
            let ink = match style.underline_color {
                Color::Default => fg,
                Color::Rgb(c) => Ink::Rgb(c),
                // The render state resolves a cell's colours, not its
                // underline's: that is resolved against the palette when drawn.
                Color::Palette(i) => Ink::Palette(i),
            };
            deco(Line::Under(style.underline), ink);
        }
        // A link (OSC 8) has no mark of its own; it is underlined while marked
        // (`underline_link`).
        if style.strikethrough {
            deco(Line::Strike, fg);
        }
        if style.overline {
            deco(Line::Over, fg);
        }
        let text = row.cell_text(cell);
        let Some(first) = text.chars().next().filter(|c| *c != ' ') else { continue };
        if boxdraw::draws(first) && text.chars().count() == 1 {
            out.shapes.push((col, cells, first, fg, alpha));
            continue;
        }
        let primary = fonts.mono(style.bold, style.italic);
        let Some(font) = fonts.cluster_font(primary, text, is_emoji(text, cells > 1)) else { continue };
        if run.as_ref().is_some_and(|r| r.font != font)
            && let Some(done) = run.take()
        {
            finish(done, &mut out, fonts);
        }
        let r = run.get_or_insert_with(|| Run { font, text: String::new(), cells: Vec::new() });
        r.cells.push((r.text.len() as u32, col, cells, fg, alpha));
        r.text.push_str(text);
    }
    if let Some(done) = run.take() {
        finish(done, &mut out, fonts);
    }
    out.provisional = fonts.deferred() != deferred;
    out
}
