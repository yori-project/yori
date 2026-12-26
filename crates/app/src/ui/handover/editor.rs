use super::{EditorScroll, shown};
use crate::language::Theirs;
use crate::model::handover::{Draft, Hit};
use crate::model::layout::Rect;
use crate::model::viewer::{Editor, char_visual_width, viewport};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::scene::{Item, Target};
use crate::ui::text::Face;
use unicode_segmentation::UnicodeSegmentation;

struct Glyph<'a> {
    text: &'a str,
    column: usize,
    columns: usize,
    left: f32,
    width: f32,
}

struct Line<'a> {
    glyphs: Vec<Glyph<'a>>,
    width: f32,
    columns: usize,
}

impl Line<'_> {
    fn x_at(&self, column: usize, cell: f32) -> f32 {
        self.glyphs
            .iter()
            .find(|glyph| column < glyph.column + glyph.columns)
            .map_or(self.width + column.saturating_sub(self.columns) as f32 * cell, |glyph| glyph.left)
    }
}

pub(super) fn draw(canvas: &mut Canvas, draft: &Draft, area: Rect, scroll: &mut EditorScroll) {
    let colours = canvas.ui();
    canvas.s.boxed(area, colours.field, colours.button_border, 1.0, 6.0);
    let inner = Rect::new(area.x + 6.0, area.y + 4.0, (area.w - 12.0).max(1.0), (area.h - 8.0).max(1.0));
    let (cell_width, line_height) = canvas.look.cell;
    let rows = (inner.h / line_height).floor().max(1.0) as usize;
    scroll.rows = rows;
    let (cursor_line, cursor_column) = draft.editor.primary_visual();
    let text = draft.editor.text();
    let lines: Vec<_> = text.split('\n').collect();
    let max_top = lines.len().saturating_sub(rows);
    let clamped = scroll.top.min(max_top);
    let top = if scroll.follow { viewport::following(cursor_line, clamped, rows, 0) } else { clamped };
    scroll.top = top;
    let cursor = layout_line(canvas, lines[cursor_line]);
    let cursor_x = cursor.x_at(cursor_column, cell_width);
    let left = if scroll.follow {
        viewport::following(
            cursor_x.ceil() as usize,
            scroll.left.max(0.0).round() as usize,
            inner.w as usize,
            (cell_width * 4.0) as usize,
        ) as f32
    } else {
        scroll.left.max(0.0)
    };
    scroll.left = left;
    canvas.s.items.push(Item::Clip(Some(inner)));
    for (line, content) in lines.into_iter().enumerate().skip(top).take(rows) {
        let row = Rect::new(inner.x, inner.y + (line - top) as f32 * line_height, inner.w, line_height);
        let layout = layout_line(canvas, content);
        draw_line(canvas, &draft.editor, (line, layout), row, left);
    }
    canvas.s.items.push(Item::Clip(None));
}

fn layout_line<'a>(canvas: &mut Canvas, text: &'a str) -> Line<'a> {
    let mut line = Line { glyphs: Vec::new(), width: 0.0, columns: 0 };
    let set = Type { face: Face::Mono, size: canvas.look.mono_size, colour: canvas.ui().text };
    for text in text.graphemes(true) {
        let columns =
            text.chars().fold(0, |width, character| width + char_visual_width(character, line.columns + width));
        let width = canvas.measure(set, text).max(columns as f32 * canvas.look.cell.0);
        line.glyphs.push(Glyph { text, column: line.columns, columns, left: line.width, width });
        line.width += width;
        line.columns += columns;
    }
    line
}

fn draw_line(canvas: &mut Canvas, editor: &Editor, line: (usize, Line<'_>), row: Rect, left: f32) {
    let colours = canvas.ui();
    let origin = row.x - left;
    for (start, end) in editor.selection_spans_on_line(line.0) {
        let start = line.1.x_at(start, canvas.look.cell.0);
        let end = line.1.x_at(end, canvas.look.cell.0);
        canvas.s.rect(Rect::new(origin + start, row.y, end - start, row.h), colours.selected, 0.0);
    }
    let set = Type { face: Face::Mono, size: canvas.look.mono_size, colour: colours.text };
    for glyph in &line.1.glyphs {
        let at = Rect::new(origin + glyph.left, row.y, glyph.width, row.h);
        if at.right() < row.x || at.x >= row.right() {
            continue;
        }
        if glyph.text != "\t" {
            canvas.text(at, set, Theirs::typed(glyph.text));
        }
        hit_glyph(canvas, row, at, line.0, glyph);
    }
    let end = (origin + line.1.width).max(row.x);
    if end < row.right() {
        let label = shown(canvas, "Edit handover brief");
        canvas.s.hit_area(
            Rect::new(end, row.y, row.right() - end, row.h),
            Target::Handover(Hit::EditorPosition { line: line.0, column: line.1.columns }),
            label,
        );
    }
    draw_carets(canvas, editor, row, line, origin);
}

fn hit_glyph(canvas: &mut Canvas, row: Rect, at: Rect, line: usize, glyph: &Glyph<'_>) {
    for (start, end, column) in
        [(at.x, at.x + at.w / 2.0, glyph.column), (at.x + at.w / 2.0, at.right(), glyph.column + glyph.columns)]
    {
        let start = start.max(row.x);
        let end = end.min(row.right());
        if end > start {
            let label = shown(canvas, "Edit handover brief");
            canvas.s.hit_area(
                Rect::new(start, row.y, end - start, row.h),
                Target::Handover(Hit::EditorPosition { line, column }),
                label,
            );
        }
    }
}

fn draw_carets(canvas: &mut Canvas, editor: &Editor, row: Rect, line: (usize, Line<'_>), origin: f32) {
    let colours = canvas.ui();
    let set = Type { face: Face::Mono, size: canvas.look.mono_size, colour: colours.text };
    for (caret_line, column, primary) in editor.carets_visual() {
        if caret_line != line.0 {
            continue;
        }
        let caret = Rect::new(origin + line.1.x_at(column, canvas.look.cell.0), row.y, 2.0, row.h);
        if caret.x < row.x || caret.x >= row.right() {
            continue;
        }
        canvas.s.rect(caret, colours.accent, 0.0);
        if primary {
            canvas.s.cursor = Some(caret);
            if let Some(marked) = &editor.marked {
                let width = canvas.measure(set, marked).max(canvas.look.cell.0);
                let mark = Rect::new(caret.x, caret.y, width, caret.h);
                canvas.s.rect(mark, colours.selected, 2.0);
                canvas.s.rect(Rect::new(mark.x, mark.bottom() - 2.0, mark.w, 2.0), colours.accent, 0.0);
                canvas.text(mark, set, Theirs::typed(marked));
            }
        }
    }
}
