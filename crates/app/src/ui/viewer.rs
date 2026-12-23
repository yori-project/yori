//! A viewer tab:
//! a pane card as a terminal's, its bar with a page mark, the file's
//! name, its folder there, "read-only" and what's to say of the file
//! (binary, cut, not valid UTF-8, too big to highlight), and below it
//! the file in the terminal's font with line numbers, highlighted in the
//! theme's syntax colours, a selection and the find field's matches. A
//! binary file, one being read or one that couldn't be read says so in
//! the middle, drawing nothing of the file.

use super::find_box;
use super::scene::{Item, Look, Scene, Target, baseline, over};
use super::text::{Face, Fonts};
use crate::model::layout::{PaneId, Rect};
use crate::model::viewer::{Shown, Viewer};
use crate::model::workspace::{Geometry, Workspace};

/// The gutter's width for a file of `lines` lines: its widest number and
/// 12 px after it.
pub fn gutter(lines: usize, cell_w: f32) -> f32 {
    let digits = lines.max(1).to_string().len().max(3) as f32;
    digits * cell_w + 12.0
}

/// The line and visual column at `(x, y)` in viewer `v` drawn in `inner`
/// (held to the text's edges), accounting for horizontal scroll.
pub fn position(v: &Viewer, inner: Rect, cell: (f32, f32), x: f32, y: f32) -> (usize, usize) {
    let lines = v.doc().map_or(0, |d| d.lines.len());
    let g = gutter(lines, cell.0);
    let row = ((y - inner.y) / cell.1).floor().max(0.0) as usize;
    let line = (v.top + row).min(lines.saturating_sub(1));
    let col = ((x - inner.x - g) / cell.0).round().max(0.0) as usize + v.left;
    let len = v.doc().and_then(|d| d.lines.get(line)).map_or(0, |l| l.chars().count());
    (line, col.min(len))
}

/// The find field drawn over a viewer, while open: what is typed.
pub struct FindField<'a> {
    /// The text so far.
    pub text: &'a str,
}

#[allow(clippy::too_many_arguments)] // one card: its model, where it goes and how it looks
pub(super) fn draw(
    s: &mut Scene,
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    g: &Geometry,
    pane: PaneId,
    v: &Viewer,
    rect: Rect,
    focused: bool,
    find: Option<&FindField>,
) {
    let theme = look.theme;
    let ui = &theme.ui;
    let border = if focused { over(ui.focus, ui.pane) } else { ui.border };
    s.boxed(rect, ui.pane, border, 1.0, theme.pane.radius);
    s.hit_area(rect, Target::Pane(pane), "");

    // The bar: as a terminal pane's (24 px, padding 0 6px 0 10px, gap 10px).
    let bar_size = look.ui_size * 11.5 / 13.0;
    let bar = Rect::new(rect.x + 1.0, rect.y + 1.0, rect.w - 2.0, theme.pane.bar_height);
    s.rect(Rect::new(bar.x, bar.bottom(), bar.w, 1.0), ui.pane_bar_border, 0.0);
    let ty = baseline(fonts, Face::Ui, bar_size, bar.y, bar.h);
    let mut right = bar.right() - 6.0;
    let close = Rect::new(right - 20.0, bar.y + (bar.h - 20.0) / 2.0, 20.0, 20.0);
    let hover_close = look.hover == Some(Target::Close(pane));
    let k = 11.0 / 24.0;
    let (cx, cy, d) = (close.x + 10.0, close.y + 10.0, 6.0 * k);
    let c = if hover_close { ui.pane_bar_title } else { ui.pane_bar_action };
    s.line((cx - d, cy - d), (cx + d, cy + d), 2.0 * k, c);
    s.line((cx + d, cy - d), (cx - d, cy + d), 2.0 * k, c);
    let close_key = w.keymap.label(crate::model::commands::Command::ClosePane).unwrap_or_default();
    s.hit_area(close, Target::Close(pane), format!("Close {} {close_key}", v.name()));
    right = close.x - 10.0;

    // Right to left: status ("read-only" / "unsaved" / "saving…" / "changed on disk"),
    // cursor count when multi-cursor, language, and file notes.
    for note in bar_notes(v).iter().rev() {
        let tw = fonts.measure(Face::Ui, bar_size, note);
        if right - tw < bar.x + 140.0 {
            break;
        }
        right -= tw;
        let colour = if note == "unsaved" || note == "changed on disk" { ui.accent } else { ui.pane_bar_text };
        text(s, right, ty, Face::Ui, bar_size, colour, note.clone());
        right -= 10.0;
    }
    // Left: a page mark, dirty indicator when unsaved, the name, folder and machine.
    let mut x = bar.x + 10.0;
    let icon_colour = if v.is_dirty() { ui.accent } else { ui.pane_bar_title };
    super::files::file_icon(s, x - 1.0, bar.y + (bar.h - 12.0) / 2.0, 12.0, icon_colour);
    x += 12.0 + 6.0;
    let display_name = if v.is_dirty() { format!("{} •", v.name()) } else { v.name() };
    let name = fonts.fit(Face::Ui, bar_size, &display_name, (right - x).max(0.0));
    let nw = fonts.measure(Face::Ui, bar_size, &name);
    text(s, x, ty, Face::Ui, bar_size, ui.pane_bar_title, name);
    x += nw + 10.0;
    let machine = w.machines.get(&v.machine).map(|m| m.name.clone()).unwrap_or_default();
    let folder = std::path::Path::new(&v.path).parent().map(|p| p.display().to_string()).unwrap_or_default();
    let place = match (folder.is_empty() || v.path.starts_with('/'), &machine) {
        (_, m) if v.path.starts_with('/') => format!("{folder} · {m}"),
        (true, m) => format!("~ · {m}"),
        (false, m) => format!("~/{folder} · {m}"),
    };
    let place = fonts.fit(Face::Ui, bar_size, &place, (right - x).max(0.0));
    text(s, x, ty, Face::Ui, bar_size, ui.pane_bar_text, place);

    // The file, under the bar, with the terminal's padding.
    let inner = g.terminal_rect(rect);
    let area = TextArea { inner, machine: &machine, rows: v.rows.max(1), focused: focused && find.is_none() };
    if !file_text(s, look, fonts, v, &area) {
        return;
    }
    // The find field: over the text's top right.
    if let Some(field) = find {
        let said = match &v.find {
            // A big file is searched on Enter, not as typed.
            _ if !v.finds_as_typed()
                && !field.text.is_empty()
                && v.find.as_ref().is_none_or(|f| f.query != field.text) =>
            {
                "Enter to find".to_string()
            }
            Some(f) if f.matches.is_empty() => "no matches".to_string(),
            Some(f) => format!("{} of {}", f.current.map_or(0, |c| c + 1), f.matches.len()),
            None => String::new(),
        };
        let width = 260.0f32.min(inner.w - 8.0).max(0.0);
        let at = Rect::new(inner.right() - width, inner.y, width, find_box::HEIGHT);
        let said_right = at.right() - 10.0;
        let shown = find_box::FindBox {
            at,
            words: field.text,
            selected: false,
            empty: "Find in file",
            said: &said,
            said_right,
        };
        find_box::draw(s, look, fonts, &shown);
    }
}

/// Where a file's text is drawn.
pub(super) struct TextArea<'a> {
    /// The rectangle.
    pub inner: Rect,
    /// The file's machine, by name, for "reading … on studio…".
    pub machine: &'a str,
    /// How many lines are drawn.
    pub rows: usize,
    /// Whether this view has keyboard focus (draws editor carets & IME preedit).
    pub focused: bool,
}

/// The file `v` shows, in `area`: its lines numbered, highlighted in the
/// theme's syntax colours, over its selection and its find's matches; or,
/// in the middle, that it is being read, couldn't be, or is binary. A
/// viewer tab draws its file with it, and the worktrees tab an unchanged
/// file. Whether its text was drawn.
pub(super) fn file_text(s: &mut Scene, look: &Look, fonts: &mut Fonts, v: &Viewer, area: &TextArea) -> bool {
    let inner = area.inner;
    let said = match &v.shown {
        Shown::Reading => Some(format!("reading {} on {}…", v.name(), area.machine)),
        Shown::Failed(why) => Some(format!("couldn't read {}: {why}", v.name())),
        Shown::Doc(d) if d.binary => Some(d.notes().join(" · ")),
        Shown::Doc(_) => None,
    };
    if let Some(words) = said {
        let size = look.ui_size;
        let fitted = fonts.fit(Face::Ui, size, &words, (inner.w - 24.0).max(0.0));
        let tw = fonts.measure(Face::Ui, size, &fitted);
        let b = baseline(fonts, Face::Ui, size, inner.y + inner.h / 2.0 - 10.0, 20.0);
        text(s, inner.x + (inner.w - tw) / 2.0, b, Face::Ui, size, look.theme.ui.label, fitted);
        return false;
    }
    let Some(doc) = v.doc() else { return false };
    let tx = inner.x + gutter(doc.lines.len(), look.cell.0);
    let text_clip = Rect::new(tx, inner.y, (inner.right() - tx).max(0.0), inner.h);
    s.items.push(Item::Clip(Some(inner)));
    for (row, line_no) in (v.top..doc.lines.len()).take(area.rows).enumerate() {
        let at = LineAt { line_no, y: inner.y + row as f32 * look.cell.1, tx };
        gutter_number(s, look, fonts, &at);
    }
    s.items.push(Item::Clip(Some(text_clip)));
    let origin_x = tx - v.left as f32 * look.cell.0;
    for (row, line_no) in (v.top..doc.lines.len()).take(area.rows).enumerate() {
        text_line(s, look, fonts, v, &LineAt { line_no, y: inner.y + row as f32 * look.cell.1, tx: origin_x });
    }
    if area.focused {
        draw_carets(s, look, fonts, v, &CaretArea { inner, tx, rows: area.rows });
    }
    s.items.push(Item::Clip(None));
    true
}

/// Notes shown right-to-left on the viewer's pane bar.
fn bar_notes(v: &Viewer) -> Vec<String> {
    let mut notes: Vec<String> = match &v.shown {
        Shown::Doc(d) => d.notes(),
        _ => Vec::new(),
    };
    if let Some(d) = v.doc().and_then(|d| d.language) {
        notes.push(d.to_string());
    }
    if let Some(ed) = &v.editor
        && ed.cursor_count() > 1
    {
        notes.push(format!("{} cursors", ed.cursor_count()));
    }
    if let Some(status) = bar_status(v) {
        notes.push(status.into());
    }
    notes
}

fn bar_status(v: &Viewer) -> Option<&'static str> {
    if !v.is_editable() {
        Some("read-only")
    } else if v.conflict.is_some() {
        Some("changed on disk")
    } else if v.saving {
        Some("saving…")
    } else if v.is_dirty() {
        Some("unsaved")
    } else {
        None
    }
}

/// Geometry needed to place editor carets and IME composition text.
struct CaretArea {
    inner: Rect,
    tx: f32,
    rows: usize,
}

/// Line number right-aligned in the gutter ending at `at.tx`.
fn gutter_number(s: &mut Scene, look: &Look, fonts: &mut Fonts, at: &LineAt) {
    let (cw, ch) = look.cell;
    let b = baseline(fonts, Face::Mono, look.mono_size, at.y, ch);
    let number = (at.line_no + 1).to_string();
    let nw = number.len() as f32 * cw;
    text(s, at.tx - 12.0 - nw, b, Face::Mono, look.mono_size, look.theme.ui.pane_bar_action, number);
}

/// Active editor carets and IME composition preedit within the visible rows.
fn draw_carets(s: &mut Scene, look: &Look, fonts: &mut Fonts, v: &Viewer, area: &CaretArea) {
    let Some(ed) = &v.editor else { return };
    let (cw, ch) = look.cell;
    let end_line = v.top + area.rows;
    for (line, col, is_primary) in ed.carets_visual() {
        if line < v.top || line >= end_line {
            continue;
        }
        let cx = area.tx + (col as f32 - v.left as f32) * cw;
        let cy = area.inner.y + (line - v.top) as f32 * ch;
        if cx < area.tx - 2.0 || cx > area.inner.right() {
            continue;
        }
        let colour = if is_primary { look.theme.ui.accent } else { look.theme.ui.accent.with_alpha(0.75) };
        let caret = Rect::new(cx, cy, 2.0, ch);
        s.rect(caret, colour, 0.0);
        if is_primary {
            s.cursor = Some(caret);
        }
        if let Some(marked) = &ed.marked {
            let mw = (marked.chars().count().max(1) as f32) * cw;
            s.rect(Rect::new(cx, cy, mw, ch), look.theme.ui.pane, 0.0);
            let b = baseline(fonts, Face::Mono, look.mono_size, cy, ch);
            text(s, cx, b, Face::Mono, look.mono_size, look.theme.look.foreground, marked.clone());
            s.rect(Rect::new(cx, cy + ch - 1.5, mw, 1.5), look.theme.ui.accent, 0.0);
        }
    }
}

/// One line of a file, where it is drawn.
struct LineAt {
    /// Which line of the file (from 0).
    line_no: usize,
    /// The top of its row.
    y: f32,
    /// Where its text starts, after the gutter.
    tx: f32,
}

/// Line `at.line_no` of the file `v` shows, at `at`: its number, right
/// in the gutter ending at `at.tx`, then its text, plain where nothing's
/// highlighted and each span in its role's colour.
fn text_line(s: &mut Scene, look: &Look, fonts: &mut Fonts, v: &Viewer, at: &LineAt) {
    let Some(doc) = v.doc() else { return };
    let theme = look.theme;
    let (cw, ch) = look.cell;
    let mono = look.mono_size;
    let fg = theme.look.foreground;
    // Each character on its cell, as a terminal's: the font's advance
    // made up to the cell's width.
    let spacing = cw - fonts.measure(Face::Mono, mono, "M");
    let line = &doc.lines[at.line_no];
    let b = baseline(fonts, Face::Mono, mono, at.y, ch);
    line_marks(s, look, v, at);
    let spans = doc.spans.get(at.line_no).map(Vec::as_slice).unwrap_or(&[]);
    let mut from = 0;
    let mut col = 0usize;
    let mut run = |s: &mut Scene, from: usize, to: usize, colour| {
        if to <= from {
            return;
        }
        let piece = &line[from..to];
        let x = at.tx + col as f32 * cw;
        s.items.push(Item::Text {
            x,
            baseline: b,
            face: Face::Mono,
            size: mono,
            spacing,
            colour,
            text: piece.to_string().into(),
        });
        col += piece.chars().count();
    };
    for span in spans {
        run(s, from, span.start.max(from), fg);
        run(s, span.start.max(from), span.end, theme.syntax_colour(span.role));
        from = span.end.max(from);
    }
    run(s, from, line.len(), fg);
}

/// What is marked on the line at `at`, under its text: the selection,
/// then the find's matches.
fn line_marks(s: &mut Scene, look: &Look, v: &Viewer, at: &LineAt) {
    let Some(line) = v.doc().and_then(|d| d.lines.get(at.line_no)) else { return };
    selection_marks(s, look, v, at, line);
    let Some(f) = &v.find else { return };
    let (cw, ch) = look.cell;
    for i in f.on_line(at.line_no) {
        let m = &f.matches[i];
        let a = line[..m.start].chars().count() as f32;
        let n = line[m.start..m.end].chars().count().max(1) as f32;
        let alpha = if f.current == Some(i) { 0.55 } else { 0.25 };
        s.rect(Rect::new(at.tx + a * cw, at.y, n * cw, ch), look.theme.ui.accent.with_alpha(alpha), 2.0);
    }
}

fn selection_marks(s: &mut Scene, look: &Look, v: &Viewer, at: &LineAt, line: &str) {
    let (cw, ch) = look.cell;
    let LineAt { line_no, y, tx } = *at;
    if let Some(ed) = &v.editor {
        for (from, to) in ed.selection_spans_on_line(line_no) {
            let r = Rect::new(tx + from as f32 * cw, y, (to - from) as f32 * cw, ch);
            s.rect(r, look.theme.look.selection, 0.0);
        }
        return;
    }
    if let Some(((l0, c0), (l1, c1))) = v.selection.map(|sel| sel.ordered())
        && (l0..=l1).contains(&line_no)
    {
        let len = line.chars().count();
        let from = if line_no == l0 { c0 } else { 0 };
        let to = if line_no == l1 { c1.min(len) } else { len + 1 };
        if to > from {
            let r = Rect::new(tx + from as f32 * cw, y, (to - from) as f32 * cw, ch);
            s.rect(r, look.theme.look.selection, 0.0);
        }
    }
}

fn text(s: &mut Scene, x: f32, baseline: f32, face: Face, size: f32, colour: crate::model::theme::Rgba, text: String) {
    s.items.push(Item::Text { x, baseline, face, size, spacing: 0.0, colour, text: text.into() });
}
