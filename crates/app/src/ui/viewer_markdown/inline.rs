//! Inline Markdown run wrapping/drawing and syntax-highlighted code lines
//! for the native GPU Markdown preview.

use super::super::scene::{Item, Look, Target, baseline};
use super::super::text::Face;
use super::super::viewer_controls::ControlHit;
use super::marks::Piece;
use super::{CodeSpec, Col, MdCtx, RunStyle};
use crate::language::Theirs;
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::viewer::markdown::MdRun;

#[derive(Clone, Copy)]
struct MonoAt {
    x: f32,
    b: f32,
    size: f32,
    max_x: f32,
}

#[derive(Clone, Copy)]
struct PieceGeom {
    x: f32,
    y: f32,
    w: f32,
    line_h: f32,
    heading: bool,
}

/// Where the next word goes, and where it is in the document's texts.
struct Cursor {
    x: f32,
    y: f32,
    text: usize,
    at: usize,
}

impl MdCtx<'_, '_> {
    /// The lines of a code block, the first being the document's text
    /// `first_text`.
    pub(super) fn draw_code_lines(&mut self, spec: CodeSpec<'_>, first_text: usize, area: Rect, ch: f32) {
        let mono = self.look.mono_size;
        let fg = self.look.theme.look.foreground;
        for (i, line) in spec.lines.iter().enumerate() {
            let ly = area.y + i as f32 * ch;
            if ly + ch < self.view.y || ly > self.view.bottom() {
                continue;
            }
            let of = (first_text + i, 0);
            self.mark_matches(Piece {
                text: line,
                of,
                face: Face::Mono,
                size: mono,
                x: area.x,
                y: ly,
                line_h: ch,
                right: area.right(),
            });
            let b = baseline(self.fonts, Face::Mono, mono, ly, ch);
            let line_spans = spec.spans.get(i).map(Vec::as_slice).unwrap_or(&[]);
            let mut from = 0usize;
            let mut cx = area.x;
            for sp in line_spans {
                let s0 = sp.start.max(from).min(line.len());
                let s1 = sp.end.max(s0).min(line.len());
                if s0 > from {
                    cx =
                        self.draw_mono_piece(&line[from..s0], MonoAt { x: cx, b, size: mono, max_x: area.right() }, fg);
                }
                if s1 > s0 {
                    let colour = self.look.theme.syntax_colour(sp.role);
                    cx = self.draw_mono_piece(
                        &line[s0..s1],
                        MonoAt { x: cx, b, size: mono, max_x: area.right() },
                        colour,
                    );
                }
                from = s1;
            }
            if from < line.len() {
                let _ = self.draw_mono_piece(&line[from..], MonoAt { x: cx, b, size: mono, max_x: area.right() }, fg);
            }
        }
    }

    fn draw_mono_piece(&mut self, piece: &str, at: MonoAt, colour: Rgba) -> f32 {
        let room = (at.max_x - at.x).max(0.0);
        if room <= 0.0 || piece.is_empty() {
            return at.x;
        }
        let shown = self.fonts.fit(Face::Mono, at.size, piece, room);
        let w = self.fonts.measure(Face::Mono, at.size, &shown);
        self.s.items.push(Item::Text {
            x: at.x,
            baseline: at.b,
            face: Face::Mono,
            size: at.size,
            spacing: 0.0,
            colour,
            text: self.look.show(Theirs::typed(shown)),
        });
        at.x + w
    }

    fn line_height(&self, style: RunStyle) -> f32 {
        let face = if style.heading { Face::UiSemibold } else { Face::Ui };
        self.fonts.line_advance(face, style.size, 1.48)
    }

    pub(super) fn runs(&mut self, runs: &[MdRun], col: Col, style: RunStyle) -> f32 {
        let line_h = self.line_height(style);
        let mut cur = Cursor { x: col.x, y: col.y, text: self.next_text(), at: 0 };
        for run in runs {
            self.place_run_words(run, col, &mut cur, style);
        }
        cur.y + line_h
    }

    fn place_run_words(&mut self, run: &MdRun, col: Col, cur: &mut Cursor, style: RunStyle) {
        let line_h = self.line_height(style);
        let (face, run_size) = run_face_size(run, style, self.fonts.set_id());
        let pad = if run.style.code || run.image_badge { 4.0 } else { 0.0 };
        let max_x = col.x + col.w;
        for piece in split_words(&run.text) {
            let of = (cur.text, cur.at);
            cur.at += piece.len();
            if piece == "\n" {
                cur.x = col.x;
                cur.y += line_h;
                continue;
            }
            let pw = self.fonts.measure(face, run_size, piece) + 2.0 * pad;
            if cur.x > col.x && cur.x + pw > max_x && !piece.trim().is_empty() {
                cur.x = col.x;
                cur.y += line_h;
            }
            if cur.x == col.x && piece.chars().all(|c| c == ' ') {
                continue;
            }
            let word =
                Piece { text: piece, of, face, size: run_size, x: cur.x + pad, y: cur.y, line_h, right: f32::INFINITY };
            self.place_piece(run, word, PieceGeom { x: cur.x, y: cur.y, w: pw, line_h, heading: style.heading });
            cur.x += pw;
        }
    }

    /// Draw `word`, unless it is out of view: then only the find's matches in it
    /// are noted.
    fn place_piece(&mut self, run: &MdRun, word: Piece<'_>, g: PieceGeom) {
        if g.y + g.line_h > self.view.y && g.y < self.view.bottom() {
            self.draw_run_piece(run, word, g);
        } else {
            self.mark_matches(word);
        }
    }

    fn draw_run_piece(&mut self, run: &MdRun, word: Piece<'_>, g: PieceGeom) {
        let ui = &self.look.theme.ui;
        let b = baseline(self.fonts, word.face, word.size, g.y, g.line_h);
        if run.style.code || run.image_badge {
            let fill = if run.image_badge { ui.selected.with_alpha(0.35) } else { ui.selected.with_alpha(0.6) };
            self.s.rect(Rect::new(g.x, g.y + 1.0, g.w, (g.line_h - 2.0).max(12.0)), fill, 4.0);
        }
        self.mark_matches(word);
        let colour = run_colour(self.look, run, g.heading);
        self.s.items.push(Item::Text {
            x: word.x,
            baseline: b,
            face: word.face,
            size: word.size,
            spacing: 0.0,
            colour,
            text: self.look.show(Theirs::typed(word.text)),
        });
        if let Some(url) = &run.link {
            let hit = Rect::new(g.x, g.y, g.w, g.line_h);
            self.s.line((g.x, b + 2.0), (g.x + g.w, b + 2.0), 1.0, ui.accent.with_alpha(0.75));
            let target = Target::ViewerControl(ControlHit::MarkdownLink { pane: self.pane, href: url.clone() });
            self.s.hit_area(hit, target, self.look.show(Theirs::path(url)));
        }
        if run.style.strike {
            let mid = (g.y + g.line_h * 0.54).round();
            self.s.line((g.x, mid), (g.x + g.w, mid), 1.0, colour.with_alpha(0.8));
        }
    }
}

fn run_face_size(run: &MdRun, style: RunStyle, set: u64) -> (Face, f32) {
    let (face, size) = if run.style.code {
        (Face::Mono, (style.size * 0.92).round())
    } else if style.heading || run.style.bold {
        (Face::UiSemibold, style.size)
    } else {
        (Face::Ui, style.size)
    };
    let face = if run.style.italic && set != 0 { face.italic(set) } else { face };
    (face, size)
}

fn run_colour(look: &Look, run: &MdRun, heading: bool) -> Rgba {
    let ui = &look.theme.ui;
    if run.link.is_some() {
        ui.accent
    } else if run.image_badge {
        ui.muted
    } else if heading {
        ui.text
    } else if run.style.italic {
        ui.secondary
    } else {
        look.theme.look.foreground
    }
}

fn split_words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '\n' {
            if i > start {
                out.push(&text[start..i]);
            }
            out.push("\n");
            start = i + 1;
        } else if c == ' ' {
            if i > start {
                out.push(&text[start..i]);
            }
            let mut end = i + 1;
            while let Some(&(ni, ' ')) = chars.peek() {
                chars.next();
                end = ni + 1;
            }
            out.push(&text[i..end]);
            start = end;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}
