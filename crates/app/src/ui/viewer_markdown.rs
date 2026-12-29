//! Native GPU renderer for CommonMark + GFM Markdown previews inside a viewer
//! pane: headings, wrapped styled runs, links, inline code pills, syntax-highlighted
//! fenced code blocks, block quotes, task lists, rules, and GFM tables.

mod inline;
mod marks;

use super::scene::{Item, Look, Scene, baseline};
use super::text::{Face, Fonts};
use crate::language::Theirs;
use crate::model::layout::{PaneId, Rect};
use crate::model::theme::Rgba;
use crate::model::viewer::markdown::{MdBlock, MdListItem, MdRun};
use crate::model::viewer::{Find, Laid, Viewer};

const MAX_COLUMN_W: f32 = 760.0;
const PAD_X: f32 = 24.0;
const PAD_Y: f32 = 16.0;

/// Target pane, viewer, and inner rectangle for drawing a Markdown preview.
pub(super) struct MdTarget<'a> {
    pub pane: PaneId,
    pub viewer: &'a Viewer,
    pub inner: Rect,
}

/// A Markdown preview as it was drawn, for its viewer to keep.
#[derive(Debug, Clone)]
pub(super) struct Drawn {
    pub pane: PaneId,
    /// How far it may scroll.
    most: f32,
    /// How tall it is in view.
    page: f32,
    /// Its blocks' heights, unless a character's font was still being read.
    laid: Option<Laid>,
    /// Where the find's current match is, from the document's top.
    match_y: Option<f32>,
}

impl Drawn {
    /// Keep in `v` how it was laid out, and scroll to a match just gone to:
    /// whether that moved it.
    pub(super) fn keep_in(&self, v: &mut Viewer) -> bool {
        v.md_max_scroll = self.most;
        v.md_scroll = v.md_scroll.clamp(0.0, self.most);
        if self.laid.is_some() {
            v.measured.clone_from(&self.laid);
        }
        if !std::mem::take(&mut v.md_to_match) {
            return false;
        }
        let Some(y) = self.match_y else { return false };
        let in_view = y >= v.md_scroll && y + PAD_Y * 2.0 <= v.md_scroll + self.page;
        if !in_view {
            v.md_scroll = (y - self.page / 3.0).clamp(0.0, self.most);
        }
        !in_view
    }
}

/// Draw the native Markdown preview for `target`, noting how on
/// `s.markdown`. Returns `true` if drawn.
pub(super) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts, target: MdTarget<'_>) -> bool {
    let MdTarget { pane, viewer, inner } = target;
    let Some(md) = viewer.markdown_doc().filter(|_| viewer.in_preview()) else { return false };
    let col_w = (inner.w - 2.0 * PAD_X).clamp(120.0, MAX_COLUMN_W);
    let col_x = inner.x + ((inner.w - col_w) / 2.0).max(PAD_X);
    let start_y = inner.y + PAD_Y - viewer.md_scroll;
    let mut laid = Laid {
        width: col_w,
        sizes: (look.ui_size, look.mono_size),
        fonts: (fonts.generation(), fonts.set_id()),
        metrics: [
            look.cell.0,
            look.cell.1,
            fonts.line_advance(Face::Ui, look.ui_size, 1.48),
            fonts.line_advance(Face::UiSemibold, look.ui_size, 1.48),
        ],
        heights: Vec::with_capacity(md.blocks.len()),
    };
    let known = viewer.measured.as_ref().filter(|m| m.same_layout(&laid));
    let unread = fonts.deferred();

    s.items.push(Item::Clip(Some(inner)));
    let find = viewer.find.as_ref().map(|find| Finding { find, text: 0, current_y: None });
    let mut ctx = MdCtx { s, look, fonts, pane, view: inner, base: look.ui_size, find };
    let to_match = viewer.md_to_match;
    let mut y = start_y;
    for (i, block) in md.blocks.iter().enumerate() {
        let height = known.and_then(|k| k.heights.get(i)).copied();
        let height = match height {
            Some(height) if ctx.passes_by(block, y, height, to_match) => height,
            _ => ctx.block(block, Col { x: col_x, y, w: col_w }) - y,
        };
        laid.heights.push(height);
        y += height;
    }
    let match_y = ctx.find.and_then(|f| f.current_y).map(|at| at - inner.y + viewer.md_scroll);
    s.items.push(Item::Clip(None));

    let total_h = (y - start_y) + 2.0 * PAD_Y;
    let laid = (fonts.deferred() == unread).then_some(laid);
    s.markdown.push(Drawn { pane, most: (total_h - inner.h).max(0.0), page: inner.h, laid, match_y });
    true
}

#[derive(Clone, Copy)]
pub(super) struct Col {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
}

#[derive(Clone, Copy)]
pub(super) struct RunStyle {
    pub(super) size: f32,
    pub(super) heading: bool,
}

#[derive(Clone, Copy)]
struct Marker {
    ordered: Option<u64>,
    idx: usize,
    checked: Option<bool>,
}

#[derive(Clone, Copy)]
pub(super) struct CodeSpec<'a> {
    pub(super) lang: Option<&'a str>,
    pub(super) lines: &'a [String],
    pub(super) spans: &'a [Vec<crate::model::highlight::Span>],
}

pub(super) struct MdCtx<'a, 'b> {
    pub(super) s: &'a mut Scene,
    pub(super) look: &'a Look<'b>,
    pub(super) fonts: &'a mut Fonts,
    pub(super) pane: PaneId,
    pub(super) view: Rect,
    base: f32,
    find: Option<Finding<'a>>,
}

/// The viewer's find, followed through the document's texts as they are laid
/// out (`MarkdownDoc::texts`).
struct Finding<'a> {
    find: &'a Find,
    /// Which text is laid out next.
    text: usize,
    /// Where the current match was laid out.
    current_y: Option<f32>,
}

impl MdCtx<'_, '_> {
    /// Whether `block`, `height` tall at `y`, is out of view and needn't be
    /// laid out: it doesn't hold the match being gone to.
    fn passes_by(&mut self, block: &MdBlock, y: f32, height: f32, to_match: bool) -> bool {
        if y + height > self.view.y && y < self.view.bottom() {
            return false;
        }
        let Some(finding) = &mut self.find else { return true };
        let texts = finding.text..finding.text + block.texts();
        let current = finding.find.current.and_then(|c| finding.find.matches.get(c));
        if to_match && current.is_some_and(|m| texts.contains(&m.line)) {
            return false;
        }
        finding.text = texts.end;
        true
    }

    fn blocks(&mut self, blocks: &[MdBlock], mut col: Col) -> f32 {
        for block in blocks {
            col.y = self.block(block, col);
        }
        col.y
    }

    fn block(&mut self, block: &MdBlock, col: Col) -> f32 {
        match block {
            MdBlock::Heading { level, runs } => self.heading(*level, runs, col),
            MdBlock::Paragraph(runs) => self.runs(runs, col, RunStyle { size: self.base, heading: false }) + 10.0,
            MdBlock::CodeBlock { lang, lines, spans } => {
                self.code_block(CodeSpec { lang: lang.as_deref(), lines, spans }, col)
            }
            MdBlock::BlockQuote(inner) => self.blockquote(inner, col),
            MdBlock::List { ordered, items } => self.list(*ordered, items, col),
            MdBlock::Rule => self.rule(col),
            MdBlock::Table { headers, rows } => self.table(headers, rows, col),
        }
    }

    fn heading(&mut self, level: u8, runs: &[MdRun], col: Col) -> f32 {
        let factor = match level {
            1 => 1.65,
            2 => 1.38,
            3 => 1.18,
            4 => 1.06,
            _ => 1.0,
        };
        let top_gap = if level <= 2 { 8.0 } else { 4.0 };
        let size = (self.base * factor).round();
        let bottom = self.runs(runs, Col { y: col.y + top_gap, ..col }, RunStyle { size, heading: true });
        if level > 2 {
            return bottom + 8.0;
        }
        if bottom > self.view.y && bottom < self.view.bottom() {
            self.s.rect(Rect::new(col.x, bottom + 4.0, col.w, 1.0), self.look.theme.ui.border.with_alpha(0.7), 0.0);
        }
        bottom + 14.0
    }

    fn blockquote(&mut self, inner: &[MdBlock], col: Col) -> f32 {
        let indent = 14.0;
        let child = Col { x: col.x + indent, y: col.y + 2.0, w: (col.w - indent).max(40.0) };
        let end_y = self.blocks(inner, child);
        let bar_h = (end_y - col.y - 8.0).max(16.0);
        if col.y + bar_h > self.view.y && col.y < self.view.bottom() {
            self.s.rect(Rect::new(col.x, col.y + 2.0, 3.0, bar_h), self.look.theme.ui.accent.with_alpha(0.65), 1.5);
        }
        end_y + 4.0
    }

    fn list(&mut self, ordered: Option<u64>, items: &[MdListItem], mut col: Col) -> f32 {
        let indent = 22.0;
        let line_h = self.fonts.line_advance(Face::Ui, self.base, 1.45);
        for (idx, item) in items.iter().enumerate() {
            if col.y + line_h > self.view.y && col.y < self.view.bottom() {
                self.draw_list_marker(Marker { ordered, idx, checked: item.checked }, col, line_h);
            }
            let child = Col { x: col.x + indent, y: col.y, w: (col.w - indent).max(40.0) };
            let next_y = self.blocks(&item.blocks, child);
            col.y = next_y.max(col.y + line_h);
        }
        col.y + 4.0
    }

    fn draw_list_marker(&mut self, marker: Marker, col: Col, line_h: f32) {
        let ui = &self.look.theme.ui;
        if let Some(done) = marker.checked {
            let box_r = Rect::new(col.x + 2.0, col.y + (line_h - 12.0) / 2.0, 12.0, 12.0);
            let fill = if done { ui.accent.with_alpha(0.25) } else { Rgba::default() };
            let border = if done { ui.accent } else { ui.muted };
            self.s.boxed(box_r, fill, border, 1.2, 3.0);
            if done {
                let (cx, cy) = (box_r.x + 6.0, box_r.y + 6.0);
                self.s.line((cx - 3.0, cy), (cx - 0.5, cy + 2.5), 1.5, ui.accent);
                self.s.line((cx - 0.5, cy + 2.5), (cx + 3.5, cy - 2.5), 1.5, ui.accent);
            }
            return;
        }
        let b = baseline(self.fonts, Face::Ui, self.base, col.y, line_h);
        let mark = match marker.ordered {
            Some(start) => format!("{}.", start + marker.idx as u64),
            None => "•".to_string(),
        };
        self.s.items.push(Item::Text {
            x: col.x + 2.0,
            baseline: b,
            face: Face::Ui,
            size: self.base,
            spacing: 0.0,
            colour: ui.muted,
            text: self.look.show(Theirs::typed(mark)),
        });
    }

    fn rule(&mut self, col: Col) -> f32 {
        let mid = col.y + 8.0;
        if mid > self.view.y && mid < self.view.bottom() {
            self.s.rect(Rect::new(col.x, mid, col.w, 1.0), self.look.theme.ui.border, 0.0);
        }
        col.y + 18.0
    }

    fn code_block(&mut self, spec: CodeSpec<'_>, col: Col) -> f32 {
        let mono = self.look.mono_size;
        let ch = self.look.cell.1.max(mono * 1.35);
        let pad = 10.0;
        let box_h = spec.lines.len().max(1) as f32 * ch + 2.0 * pad;
        let box_r = Rect::new(col.x, col.y, col.w, box_h);
        let first_text = self.pass_code_texts(spec.lines.len(), (col.y + pad, ch));
        if box_r.bottom() > self.view.y && box_r.y < self.view.bottom() {
            let ui = &self.look.theme.ui;
            self.s.boxed(box_r, ui.selected.with_alpha(0.32), ui.border.with_alpha(0.75), 1.0, 6.0);
            if let Some(tag) = spec.lang {
                let small = (self.base * 10.5 / 13.0).round();
                let tw = self.fonts.measure(Face::Ui, small, tag);
                let lb = baseline(self.fonts, Face::Ui, small, box_r.y + 4.0, 14.0);
                self.s.items.push(Item::Text {
                    x: box_r.right() - pad - tw,
                    baseline: lb,
                    face: Face::Ui,
                    size: small,
                    spacing: 0.0,
                    colour: ui.label,
                    text: self.look.show(Theirs::name(tag)),
                });
            }
            let inner = Rect::new(box_r.x + pad, box_r.y + pad, (col.w - 2.0 * pad).max(20.0), box_h);
            self.draw_code_lines(spec, first_text, inner, ch);
        }
        col.y + box_h + 12.0
    }

    fn table(&mut self, headers: &[Vec<MdRun>], rows: &[Vec<Vec<MdRun>>], col: Col) -> f32 {
        let cols = headers.len().max(rows.iter().map(Vec::len).max().unwrap_or(0)).max(1);
        let col_w = (col.w / cols as f32).max(40.0);
        let start_y = col.y;
        let mut y = col.y;
        if !headers.is_empty() {
            y = self.draw_table_row(headers, Col { y, ..col }, col_w, true) + 2.0;
        }
        for row in rows {
            let slice = &row[..row.len().min(cols)];
            y = self.draw_table_row(slice, Col { y, ..col }, col_w, false) + 1.0;
        }
        if y > self.view.y && start_y < self.view.bottom() {
            let r = Rect::new(col.x, start_y, col.w, (y - start_y).max(1.0));
            self.s.boxed(r, Rgba::default(), self.look.theme.ui.border.with_alpha(0.75), 1.0, 5.0);
        }
        y + 12.0
    }

    fn draw_table_row(&mut self, cells: &[Vec<MdRun>], col: Col, col_w: f32, heading: bool) -> f32 {
        let pad = 6.0;
        let mut row_end = col.y;
        let style = RunStyle { size: self.base, heading };
        for (c, cell) in cells.iter().enumerate() {
            let cell_col = Col { x: col.x + c as f32 * col_w + pad, y: col.y + 4.0, w: (col_w - 2.0 * pad).max(20.0) };
            row_end = row_end.max(self.runs(cell, cell_col, style) + 4.0);
        }
        if row_end > self.view.y && col.y < self.view.bottom() {
            let border = if heading { self.look.theme.ui.border } else { self.look.theme.ui.border.with_alpha(0.5) };
            self.s.rect(Rect::new(col.x, row_end, col.w, 1.0), border, 0.0);
        }
        row_end
    }
}

#[test]
fn multiline_advances_follow_ui_and_heading() {
    crate::ui::scene::tests::with_look(None, |look, fonts| {
        let mut faces = crate::model::look::fonts::Faces::default();
        faces.ui.line_height = Some(2.);
        faces.heading.line_height = Some(3.);
        let set = fonts.install(&faces, &Default::default(), 13., &mut vec![]);
        let _guard = fonts.enter(set.id);
        let mut s = Scene::default();
        let mut ctx = MdCtx { s: &mut s, look, fonts, pane: PaneId(1), view: Rect::default(), base: 13., find: None };
        for (heading, h) in [(false, 26.), (true, 39.)] {
            assert_eq!(ctx.runs(&[], Col { x: 0., y: 0., w: 300. }, RunStyle { size: 13., heading }), h);
        }
    });
}
