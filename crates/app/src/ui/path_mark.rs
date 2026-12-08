//! A machine's path mark (the `PathOnCard` board's three
//! 20 × 12 marks): two filled ends joined in green for direct, two ends
//! through a small box for the relay, and two open ends joined by dashes
//! that move, in the accent, while a move to direct is under way. Drawn
//! from the board's own coordinates, scaled to the width asked.

use super::scene::{Look, Scene};
use crate::model::layout::Rect;
use crate::model::machine_path::Mark;
use crate::model::theme::Rgba;

/// The board's mark is this many units wide, and [`HEIGHT`] high.
const WIDTH: f32 = 20.0;
const HEIGHT: f32 = 12.0;

/// How long the moving dashes take to go round once (the board's 0.8 s
/// for 8 units).
const MOVING_ROUND: f32 = 0.8;

/// The mark's size, `width` wide: (width, height).
pub(crate) fn size(width: f32) -> (f32, f32) {
    (width, width * HEIGHT / WIDTH)
}

/// Where a mark `width` wide goes, its left at `x`, centred on `mid`.
pub(crate) fn centred(x: f32, mid: f32, width: f32) -> Rect {
    let (w, h) = size(width);
    Rect::new(x, mid - h / 2.0, w, h)
}

/// Draw `mark` in `place`: at its top-left, its width ([`size`] gives
/// its height).
pub(crate) fn path_mark(s: &mut Scene, look: &Look, mark: Mark, place: Rect) {
    let (x, y) = (place.x, place.y);
    let k = place.w / WIDTH;
    let at = |px: f32, py: f32| (x + px * k, y + py * k);
    let ui = &look.theme.ui;
    match mark {
        Mark::Direct => {
            let colour = ui.running;
            s.dot(x + 3.5 * k, y + 6.0 * k, 4.4 * k, colour);
            s.dot(x + 16.5 * k, y + 6.0 * k, 4.4 * k, colour);
            s.line(at(5.8, 6.0), at(14.2, 6.0), 1.7 * k, colour);
        }
        Mark::Relay => {
            let colour = ui.secondary;
            ring(s, at(3.0, 9.5), 2.0 * k, 1.5 * k, colour);
            ring(s, at(17.0, 9.5), 2.0 * k, 1.5 * k, colour);
            let (bx, by) = at(8.0, 0.8);
            s.boxed(Rect::new(bx, by, 4.0 * k, 4.0 * k), Rgba::default(), colour, 1.5 * k, k);
            s.line(at(4.4, 8.0), at(8.0, 4.4), 1.5 * k, colour);
            s.line(at(15.6, 8.0), at(12.0, 4.4), 1.5 * k, colour);
        }
        Mark::Moving => {
            let colour = ui.accent;
            ring(s, at(3.5, 6.0), 2.2 * k, 1.7 * k, colour);
            ring(s, at(16.5, 6.0), 2.2 * k, 1.7 * k, colour);
            for (from, to) in dashes(moving_phase()) {
                s.line(at(from, 6.0), at(to, 6.0), 1.7 * k, colour);
            }
        }
    }
}

/// A circle's outline: centre, radius, stroke.
fn ring(s: &mut Scene, centre: (f32, f32), r: f32, stroke: f32, colour: Rgba) {
    let (cx, cy) = centre;
    let d = 2.0 * r;
    s.boxed(Rect::new(cx - r, cy - r, d, d), Rgba::default(), colour, stroke, r);
}

/// How far the moving dashes have gone round now, in units (0 to 4).
fn moving_phase() -> f32 {
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let start = *START.get_or_init(std::time::Instant::now);
    let round = start.elapsed().as_secs_f32() % MOVING_ROUND / MOVING_ROUND;
    round * 8.0 % 4.0
}

/// The board's dashes (2 on, 2 off) between the two ends, 5.8 to 14.2,
/// moved `phase` units along: each dash's start and end, cut at the ends.
fn dashes(phase: f32) -> Vec<(f32, f32)> {
    let (from, to) = (5.8, 14.2);
    let mut start = from - 4.0 + phase;
    let mut out = Vec::new();
    while start < to {
        let (a, b) = (start.max(from), (start + 2.0).min(to));
        if b > a {
            out.push((a, b));
        }
        start += 4.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dashes_stay_between_the_ends_and_move_with_their_phase() {
        let still = dashes(0.0);
        assert!(still.iter().all(|(a, b)| *a >= 5.8 && *b <= 14.2 && b > a), "{still:?}");
        let on: f32 = still.iter().map(|(a, b)| b - a).sum();
        assert!((on - 4.4).abs() < 0.01, "about half the line is dashes: {on}");
        assert_ne!(dashes(1.0), still, "moved");
        assert_eq!(dashes(4.0), still, "once round, as it was");
    }
}
