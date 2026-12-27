//! The pane bar's icons: strokes on a 24-unit grid, scaled to `size`
//! (client.md, Icons).

use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::ui::scene::Scene;

pub(in crate::ui) fn cross(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let d = 6.0 * k;
    s.line((cx - d, cy - d), (cx + d, cy + d), 2.0 * k, colour);
    s.line((cx + d, cy - d), (cx - d, cy + d), 2.0 * k, colour);
}

pub(in crate::ui) fn split_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = 2.0 * k;
    // A rounded box (x 3–21, y 4–20, r 3) split down the middle.
    let rect =
        Rect::new(cx - 9.0 * k - stroke / 2.0, cy - 8.0 * k - stroke / 2.0, 18.0 * k + stroke, 16.0 * k + stroke);
    s.boxed(rect, Rgba::default(), colour, stroke, 3.0 * k + stroke / 2.0);
    s.line((cx, cy - 8.0 * k), (cx, cy + 8.0 * k), stroke, colour);
}

/// A person with a plus (client.md, Icons): invite people.
pub(super) fn invite_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = 2.0 * k;
    let p = |x: f32, y: f32| (cx + (x - 12.0) * k, cy + (y - 12.0) * k);
    // The head: a ring at (9, 8), radius 4.
    let (hx, hy) = p(9.0, 8.0);
    let r = 4.0 * k + stroke / 2.0;
    s.boxed(Rect::new(hx - r, hy - r, 2.0 * r, 2.0 * r), Rgba::default(), colour, stroke, r);
    // The shoulders: an arch from (2, 21) up to (16, 21), in a few strokes.
    let arch = [(2.0, 21.0), (2.6, 18.0), (4.5, 15.8), (9.0, 14.8), (13.5, 15.8), (15.4, 18.0), (16.0, 21.0)];
    for pair in arch.windows(2) {
        s.line(p(pair[0].0, pair[0].1), p(pair[1].0, pair[1].1), stroke, colour);
    }
    // The plus, to the right.
    s.line(p(19.0, 8.0), p(19.0, 14.0), stroke, colour);
    s.line(p(16.0, 11.0), p(22.0, 11.0), stroke, colour);
}

/// A small down chevron, `size` wide, centred on `(cx, cy)`: the branch
/// opens a list.
pub(super) fn down_chevron(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let (d, h) = (size / 2.0, size / 4.0);
    let stroke = crate::ui::files::STROKE;
    s.line((cx - d, cy - h), (cx, cy + h), stroke, colour);
    s.line((cx, cy + h), (cx + d, cy - h), stroke, colour);
}

/// A tab over a pane, an arrow rising out of it: move this pane to a tab
/// of its own.
pub(super) fn to_tab_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let p = |x: f32, y: f32| (cx + (x - 12.0) * k, cy + (y - 12.0) * k);
    let stroke = 2.0 * k;
    let outline = [(3.0, 21.0), (3.0, 3.0), (11.0, 3.0), (11.0, 8.0), (21.0, 8.0), (21.0, 21.0), (3.0, 21.0)];
    for pair in outline.windows(2) {
        s.line(p(pair[0].0, pair[0].1), p(pair[1].0, pair[1].1), stroke, colour);
    }
    for (a, b) in [((13.0, 18.0), (13.0, 11.0)), ((10.0, 14.0), (13.0, 11.0)), ((16.0, 14.0), (13.0, 11.0))] {
        s.line(p(a.0, a.1), p(b.0, b.1), stroke, colour);
    }
}

/// Corner arrows: zoom this pane.
pub(super) fn zoom_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let p = |x: f32, y: f32| (cx + (x - 12.0) * k, cy + (y - 12.0) * k);
    let stroke = 2.0 * k;
    for (a, b) in [
        ((4.0, 9.0), (4.0, 4.0)),
        ((4.0, 4.0), (9.0, 4.0)),
        ((4.0, 4.0), (10.0, 10.0)),
        ((20.0, 15.0), (20.0, 20.0)),
        ((20.0, 20.0), (15.0, 20.0)),
        ((20.0, 20.0), (14.0, 14.0)),
    ] {
        s.line(p(a.0, a.1), p(b.0, b.1), stroke, colour);
    }
}

/// The terminal: `>_`, centred on `(cx, cy)`, with no box (the sidebar's own,
/// `files::terminal_icon`).
pub(in crate::ui) fn terminal_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    crate::ui::files::terminal_icon(s, cx - size / 2.0, cy - size / 2.0, size, colour);
}

/// A clean globe icon on a 24-unit grid, centred on `(cx, cy)`: embedded browser.
pub(in crate::ui) fn globe_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = (1.8 * k).max(1.0);
    let r = 9.0 * k;
    s.boxed(Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), Rgba::default(), colour, stroke, r);
    // Equator and central meridian.
    s.line((cx - r + stroke * 0.5, cy), (cx + r - stroke * 0.5, cy), stroke, colour);
    s.line((cx, cy - r + stroke * 0.5), (cx, cy + r - stroke * 0.5), stroke, colour);
    // Inner latitude/longitude ellipse hint.
    let rx = 4.6 * k;
    s.boxed(Rect::new(cx - rx, cy - r, 2.0 * rx, 2.0 * r), Rgba::default(), colour, stroke, rx);
}

/// A desktop monitor icon on a 24-unit grid, centred on `(cx, cy)`: Remote Desktop.
pub(in crate::ui) fn monitor_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = (1.8 * k).max(1.0);
    let p = |x: f32, y: f32| (cx + (x - 12.0) * k, cy + (y - 12.0) * k);
    let (x0, y0) = p(2.0, 3.0);
    s.boxed(Rect::new(x0, y0, 20.0 * k, 14.0 * k), Rgba::default(), colour, stroke, 2.5 * k);
    s.line(p(12.0, 17.0), p(12.0, 21.0), stroke, colour);
    s.line(p(7.5, 21.0), p(16.5, 21.0), stroke, colour);
}

/// Microphone icon on a 24-unit grid, centred on `(cx, cy)` (M10i).
pub(in crate::ui) fn mic_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = 2.0 * k;
    let p = |x: f32, y: f32| (cx + (x - 12.0) * k, cy + (y - 12.0) * k);
    // Capsule body: x 9..15, y 3..13, rounded pill.
    let (x0, y0) = p(9.0, 3.0);
    s.boxed(Rect::new(x0, y0, 6.0 * k, 10.0 * k), Rgba::default(), colour, stroke, 3.0 * k);
    // Pickup cup arc around bottom of capsule.
    let arc = [(5.5, 11.0), (6.2, 14.5), (8.5, 16.8), (12.0, 17.5), (15.5, 16.8), (17.8, 14.5), (18.5, 11.0)];
    for pair in arc.windows(2) {
        s.line(p(pair[0].0, pair[0].1), p(pair[1].0, pair[1].1), stroke, colour);
    }
    // Stem and base.
    s.line(p(12.0, 17.5), p(12.0, 21.0), stroke, colour);
    s.line(p(8.5, 21.0), p(15.5, 21.0), stroke, colour);
}
