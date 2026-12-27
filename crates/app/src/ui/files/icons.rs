//! The sidebar's icons: strokes on the 24-unit grid (client.md, Icons), as
//! the board's, each in one stroke width. Its own module as the marks the
//! rows draw, apart from the rows themselves.

use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::ui::scene::Scene;

/// Every sidebar icon's one stroke: 1.2 px at 1×, so they read alike
/// whatever their size. The machines' icons
/// keep 1.5 px: they head their rows.
pub(crate) const STROKE: f32 = 1.2;

fn poly(s: &mut Scene, x: f32, y: f32, k: f32, points: &[(f32, f32)], closed: bool, colour: Rgba) {
    let at = |(px, py): (f32, f32)| (x + px * k, y + py * k);
    for pair in points.windows(2) {
        s.line(at(pair[0]), at(pair[1]), STROKE, colour);
    }
    if closed && let (Some(first), Some(last)) = (points.first(), points.last()) {
        s.line(at(*last), at(*first), STROKE, colour);
    }
}

/// The board's folder: `M3 7h6l2 2h10v10H3z`.
pub(crate) fn folder_icon(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    poly(s, x, y, k, &[(3.0, 7.0), (9.0, 7.0), (11.0, 9.0), (21.0, 9.0), (21.0, 19.0), (3.0, 19.0)], true, colour);
}

/// The board's group: a rounded box with a band across its top.
pub(super) fn group_icon(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    // A box with two more behind it, each up and to the right: a group of pins,
    // not a folder.
    let k = size / 24.0;
    let r = |x0: f32, y0: f32| Rect::new(x + x0 * k, y + y0 * k, 13.0 * k, 11.0 * k);
    let back = [r(9.0, 3.0), r(6.0, 6.5)];
    for b in back {
        // Only its top and right edges show past the one in front.
        s.line((b.x + 3.0 * k, b.y), (b.right(), b.y), STROKE, colour);
        s.line((b.right(), b.y), (b.right(), b.bottom() - 3.0 * k), STROKE, colour);
    }
    s.boxed(r(3.0, 10.0), Rgba::default(), colour, STROKE, 2.0 * k);
}

/// A terminal: `>_`, a prompt's chevron and an underscore, drawn as
/// strokes with no box, filling most of its box.
pub(crate) fn terminal_icon(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    poly(s, x, y, k, &[(3.0, 4.5), (11.0, 12.0), (3.0, 19.5)], false, colour);
    s.line((x + 13.0 * k, y + 19.5 * k), (x + 21.5 * k, y + 19.5 * k), STROKE, colour);
}

/// `>_` sitting on a line of text whose baseline is `b`, as tall as its
/// capitals `cap`: where it ends.
pub(crate) fn prompt_icon(s: &mut Scene, x: f32, b: f32, cap: f32, colour: Rgba) -> f32 {
    let w = cap * 0.55;
    let top = b - cap;
    s.line((x + 0.5, top), (x + w, b - cap / 2.0), STROKE, colour);
    s.line((x + w, b - cap / 2.0), (x + 0.5, b), STROKE, colour);
    s.line((x + w + 1.5, b), (x + w + 1.5 + cap * 0.6, b), STROKE, colour);
    x + w + 1.5 + cap * 0.6
}

/// Code: `</>`, two angle brackets and a slash, drawn as strokes. Open
/// a folder in the editor, whichever it is, when the editor has no mark
/// of its own.
pub(crate) fn code_icon(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    poly(s, x, y, k, &[(8.0, 6.0), (2.5, 12.0), (8.0, 18.0)], false, colour);
    poly(s, x, y, k, &[(16.0, 6.0), (21.5, 12.0), (16.0, 18.0)], false, colour);
    poly(s, x, y, k, &[(14.0, 4.0), (10.0, 20.0)], false, colour);
}

/// The board's chevron: right when collapsed, down when expanded.
pub(crate) fn chevron(s: &mut Scene, x: f32, y: f32, size: f32, down: bool, colour: Rgba) {
    let k = size / 24.0;
    let points: &[(f32, f32)] =
        if down { &[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)] } else { &[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)] };
    poly(s, x, y, k, points, false, colour);
}

/// A page with its corner folded.
pub(crate) fn file_icon(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    poly(s, x, y, k, &[(6.0, 3.0), (14.0, 3.0), (18.0, 7.0), (18.0, 21.0), (6.0, 21.0)], true, colour);
    poly(s, x, y, k, &[(14.0, 3.0), (14.0, 7.0), (18.0, 7.0)], false, colour);
}

/// A pushpin, tilted 45°: its head, its body narrowing to
/// a collar, and its needle; the head and body filled once pinned.
pub(crate) fn pin_icon(s: &mut Scene, x: f32, y: f32, size: f32, filled: bool, colour: Rgba) {
    let k = size / 24.0;
    // Drawn upright on the 24-unit grid, turned 45° clockwise about its
    // middle, so the needle points down and left.
    let (c, sn) = (std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2);
    let at = |(px, py): (f32, f32)| {
        let (dx, dy) = (px - 12.0, py - 12.0);
        (x + (12.0 + dx * c - dy * sn) * k, y + (12.0 + dx * sn + dy * c) * k)
    };
    let head = [(8.5, 2.5), (15.5, 2.5), (15.5, 5.0), (8.5, 5.0)];
    let body = [(9.5, 5.0), (14.5, 5.0), (16.0, 12.5), (8.0, 12.5)];
    if filled {
        for shape in [&head, &body] {
            s.triangle([at(shape[0]), at(shape[1]), at(shape[2])], colour);
            s.triangle([at(shape[0]), at(shape[2]), at(shape[3])], colour);
        }
    }
    for shape in [&head, &body] {
        for i in 0..4 {
            s.line(at(shape[i]), at(shape[(i + 1) % 4]), STROKE, colour);
        }
    }
    // The collar, wider than the body, then the needle.
    s.line(at((6.0, 12.5)), at((18.0, 12.5)), STROKE, colour);
    s.line(at((12.0, 12.5)), at((12.0, 21.5)), STROKE, colour);
}

/// Two pages, one over the other: copy.
pub(in crate::ui) fn copy_icon(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = STROKE;
    s.boxed(Rect::new(x + 8.0 * k, y + 8.0 * k, 13.0 * k, 13.0 * k), Rgba::default(), colour, stroke, 2.0 * k);
    poly(s, x, y, k, &[(16.0, 4.0), (4.0, 4.0), (4.0, 16.0)], false, colour);
}

/// An eye: hidden files shown; struck through, hidden.
pub(crate) fn eye_icon(s: &mut Scene, x: f32, y: f32, size: f32, struck: bool, colour: Rgba) {
    let k = size / 24.0;
    let stroke = STROKE;
    poly(s, x, y, k, &[(2.0, 12.0), (7.0, 7.0), (17.0, 7.0), (22.0, 12.0), (17.0, 17.0), (7.0, 17.0)], true, colour);
    s.boxed(Rect::new(x + 9.5 * k, y + 9.5 * k, 5.0 * k, 5.0 * k), colour, colour, stroke, 2.5 * k);
    if struck {
        s.line((x + 4.0 * k, y + 20.0 * k), (x + 20.0 * k, y + 4.0 * k), stroke, colour);
    }
}
