//! Box drawing, block elements, braille and the powerline triangles drawn
//! as shapes rather than glyphs (client.md), so lines meet
//! across cells at any size and line height: a font's own box glyphs leave
//! gaps at a 1.55 line height.

use super::scene::Scene;
use crate::model::layout::Rect;
use crate::model::theme::Rgba;

/// Whether `c` is drawn as a shape.
pub fn draws(c: char) -> bool {
    matches!(c as u32, 0x2500..=0x259F | 0x2800..=0x28FF | 0xE0B0..=0xE0B3)
}

/// A line's weight on one side of the cell's centre.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum W {
    None,
    Light,
    Heavy,
    Double,
}

/// The four arms (up, right, down, left) of the box drawing characters
/// from U+2500, `None` for the ones drawn otherwise (dashes, arcs, diagonals).
fn arms(c: char) -> Option<[W; 4]> {
    use W::{Double as D, Heavy as H, Light as L, None as N};
    let i = (c as u32).checked_sub(0x2500)? as usize;
    // Each entry: up, right, down, left, as the Unicode chart names them.
    const T: [[W; 4]; 0x80] = [
        [N, L, N, L],
        [N, H, N, H],
        [L, N, L, N],
        [H, N, H, N], // ─ ━ │ ┃
        [N, N, N, N],
        [N, N, N, N],
        [N, N, N, N],
        [N, N, N, N], // dashes
        [N, N, N, N],
        [N, N, N, N],
        [N, N, N, N],
        [N, N, N, N], // dashes
        [N, L, L, N],
        [N, H, L, N],
        [N, L, H, N],
        [N, H, H, N], // ┌ ┍ ┎ ┏
        [N, N, L, L],
        [N, N, L, H],
        [N, N, H, L],
        [N, N, H, H], // ┐ ┑ ┒ ┓
        [L, L, N, N],
        [L, H, N, N],
        [H, L, N, N],
        [H, H, N, N], // └ ┕ ┖ ┗
        [L, N, N, L],
        [L, N, N, H],
        [H, N, N, L],
        [H, N, N, H], // ┘ ┙ ┚ ┛
        [L, L, L, N],
        [L, H, L, N],
        [H, L, L, N],
        [L, L, H, N], // ├ ┝ ┞ ┟
        [H, L, H, N],
        [H, H, L, N],
        [L, H, H, N],
        [H, H, H, N], // ┠ ┡ ┢ ┣
        [L, N, L, L],
        [L, N, L, H],
        [H, N, L, L],
        [L, N, H, L], // ┤ ┥ ┦ ┧
        [H, N, H, L],
        [H, N, L, H],
        [L, N, H, H],
        [H, N, H, H], // ┨ ┩ ┪ ┫
        [N, L, L, L],
        [N, L, L, H],
        [N, H, L, L],
        [N, H, L, H], // ┬ ┭ ┮ ┯
        [N, L, H, L],
        [N, L, H, H],
        [N, H, H, L],
        [N, H, H, H], // ┰ ┱ ┲ ┳
        [L, L, N, L],
        [L, L, N, H],
        [L, H, N, L],
        [L, H, N, H], // ┴ ┵ ┶ ┷
        [H, L, N, L],
        [H, L, N, H],
        [H, H, N, L],
        [H, H, N, H], // ┸ ┹ ┺ ┻
        [L, L, L, L],
        [L, L, L, H],
        [L, H, L, L],
        [L, H, L, H], // ┼ ┽ ┾ ┿
        [H, L, L, L],
        [L, L, H, L],
        [H, L, H, L],
        [H, L, L, H], // ╀ ╁ ╂ ╃
        [H, H, L, L],
        [L, L, H, H],
        [L, H, H, L],
        [H, H, L, H], // ╄ ╅ ╆ ╇
        [L, H, H, H],
        [H, L, H, H],
        [H, H, H, L],
        [H, H, H, H], // ╈ ╉ ╊ ╋
        [N, N, N, N],
        [N, N, N, N],
        [N, N, N, N],
        [N, N, N, N], // dashes
        [N, D, N, D],
        [D, N, D, N],
        [N, D, L, N],
        [N, L, D, N], // ═ ║ ╒ ╓
        [N, D, D, N],
        [N, N, L, D],
        [N, N, D, L],
        [N, N, D, D], // ╔ ╕ ╖ ╗
        [L, D, N, N],
        [D, L, N, N],
        [D, D, N, N],
        [L, N, N, D], // ╘ ╙ ╚ ╛
        [D, N, N, L],
        [D, N, N, D],
        [L, D, L, N],
        [D, L, D, N], // ╜ ╝ ╞ ╟
        [D, D, D, N],
        [L, N, L, D],
        [D, N, D, L],
        [D, N, D, D], // ╠ ╡ ╢ ╣
        [N, D, L, D],
        [N, L, D, L],
        [N, D, D, D],
        [L, D, N, D], // ╤ ╥ ╦ ╧
        [D, L, N, L],
        [D, D, N, D],
        [L, D, L, D],
        [D, L, D, L], // ╨ ╩ ╪ ╫
        [D, D, D, D],
        [N, N, N, N],
        [N, N, N, N],
        [N, N, N, N], // ╬ arcs
        [N, N, N, N],
        [N, N, N, N],
        [N, N, N, N],
        [N, N, N, N], // arc, diagonals
        [N, N, N, L],
        [L, N, N, N],
        [N, L, N, N],
        [N, N, L, N], // ╴ ╵ ╶ ╷
        [N, N, N, H],
        [H, N, N, N],
        [N, H, N, N],
        [N, N, H, N], // ╸ ╹ ╺ ╻
        [N, H, N, L],
        [L, N, H, N],
        [N, L, N, H],
        [H, N, L, N], // ╼ ╽ ╾ ╿
    ];
    let a = *T.get(i)?;
    (a != [N, N, N, N]).then_some(a)
}

/// Draw `c` in `cell` in `colour`. `false` if `c` isn't one of the shapes.
pub fn draw(s: &mut Scene, c: char, cell: Rect, colour: Rgba) -> bool {
    let u = c as u32;
    let (x, y, w, h) = (cell.x, cell.y, cell.w, cell.h);
    let light = (w / 8.0).round().max(1.0);
    let heavy = light * 2.0;
    // The centre lines, on whole pixels so cells meet.
    let cx = x + (w / 2.0).floor();
    let cy = y + (h / 2.0).floor();
    let rect = |s: &mut Scene, x0: f32, y0: f32, x1: f32, y1: f32| {
        if x1 > x0 && y1 > y0 {
            s.rect(Rect::new(x0, y0, x1 - x0, y1 - y0), colour, 0.0);
        }
    };
    if let Some(a) = arms(c) {
        let thick = |w: W| match w {
            W::None => 0.0,
            W::Light | W::Double => light,
            W::Heavy => heavy,
        };
        // A double line's two strokes sit `g` either side of the centre.
        let g = light;
        // Where a stroke `off` from centre line `c`, `tk` thick, lies across
        // its own direction: [lo, hi), on whole pixels.
        let span = |c: f32, off: f32, tk: f32| {
            let lo = c + off - (tk / 2.0).floor();
            (lo, lo + tk)
        };
        for (side, weight) in a.iter().enumerate() {
            let t = thick(*weight);
            if t == 0.0 {
                continue;
            }
            let vertical = side == 0 || side == 2;
            // Toward the cell's far end (right, down) or near end (up, left).
            let forward = side == 1 || side == 2;
            // The centre along this arm, and the arms across it (on the
            // near and far side of the stroke's own offset).
            let (c, c_across) = if vertical { (cy, cx) } else { (cx, cy) };
            let (neg, pos) = if vertical { (3, 1) } else { (0, 2) };
            let opposite = (side + 2) % 4;
            // Where the stroke ends at the centre: the far edge of the
            // stroke `off` across it it must cover (or the centre itself).
            let meet = |off: f32, tk: f32| {
                let (lo, hi) = span(c, off, tk);
                if forward { lo } else { hi }
            };
            let thickest = thick(a[neg]).max(thick(a[pos]));
            let strokes: Vec<(f32, f32)> = if *weight == W::Double {
                [(-g, neg, pos), (g, pos, neg)]
                    .into_iter()
                    .map(|(off, near, far)| {
                        // The side of the centre this stroke is on, along the arm.
                        let toward = if forward { g } else { -g };
                        let end = if a[near] == W::Double {
                            meet(toward, light) // the near arm's stroke on this side
                        } else if a[near] != W::None {
                            meet(0.0, thick(a[near])) // a single line across
                        } else if a[opposite] == W::Double {
                            c // runs on through the centre
                        } else if a[far] == W::Double {
                            meet(-toward, light) // a corner's outer stroke
                        } else if a[far] != W::None {
                            meet(0.0, thick(a[far]))
                        } else {
                            c
                        };
                        (off, end)
                    })
                    .collect()
            } else if a[neg] == W::Double || a[pos] == W::Double {
                // A single line meeting a double one covers both its strokes.
                vec![(0.0, meet(if forward { -g } else { g }, light))]
            } else if thickest > 0.0 {
                vec![(0.0, meet(0.0, thickest))]
            } else {
                vec![(0.0, c)]
            };
            for (off, end) in strokes {
                let (lo, hi) = span(c_across, off, t);
                let (a0, a1) = match (vertical, forward) {
                    (true, false) => (y, end),
                    (true, true) => (end, y + h),
                    (false, false) => (x, end),
                    (false, true) => (end, x + w),
                };
                if vertical {
                    rect(s, lo, a0, hi, a1);
                } else {
                    rect(s, a0, lo, a1, hi);
                }
            }
        }
        return true;
    }
    match u {
        // Dashed lines: triple (2504–250B) and double (254C–254F), light and heavy.
        0x2504..=0x250B | 0x254C..=0x254F => {
            let (n, horizontal, t) = match u {
                0x2504 => (3, true, light),
                0x2505 => (3, true, heavy),
                0x2506 => (3, false, light),
                0x2507 => (3, false, heavy),
                0x2508 => (4, true, light),
                0x2509 => (4, true, heavy),
                0x250A => (4, false, light),
                0x250B => (4, false, heavy),
                0x254C => (2, true, light),
                0x254D => (2, true, heavy),
                0x254E => (2, false, light),
                _ => (2, false, heavy),
            };
            for i in 0..n {
                let k = i as f32;
                if horizontal {
                    let seg = w / n as f32;
                    let y0 = (cy - (t / 2.0).floor()).round();
                    rect(s, (x + k * seg).round(), y0, (x + k * seg + seg * 0.6).round(), y0 + t);
                } else {
                    let seg = h / n as f32;
                    let x0 = (cx - (t / 2.0).floor()).round();
                    rect(s, x0, (y + k * seg).round(), x0 + t, (y + k * seg + seg * 0.6).round());
                }
            }
        }
        // Arcs: a straight run into a quarter circle, so they join lines.
        0x256D..=0x2570 => {
            let r = (w.min(h) / 2.0).floor().max(1.0);
            let (lx, ly) = (cx + light / 2.0, cy + light / 2.0);
            // Which way the arc's ends go: (horizontal end, vertical end).
            let (dx, dy) = match u {
                0x256D => (1.0, 1.0),   // ╭ down and right
                0x256E => (-1.0, 1.0),  // ╮ down and left
                0x256F => (-1.0, -1.0), // ╯ up and left
                _ => (1.0, -1.0),       // ╰ up and right
            };
            let centre = (lx + dx * r, ly + dy * r);
            let steps = 8;
            let mut last = (lx, ly + dy * r);
            for i in 1..=steps {
                let a = std::f32::consts::FRAC_PI_2 * i as f32 / steps as f32;
                let p = (centre.0 - dx * r * a.cos(), centre.1 - dy * r * a.sin());
                s.line(last, p, light, colour);
                last = p;
            }
            let edge_x = if dx > 0.0 { x + w } else { x };
            let edge_y = if dy > 0.0 { y + h } else { y };
            s.line((lx + dx * r, ly), (edge_x, ly), light, colour);
            s.line((lx, ly + dy * r), (lx, edge_y), light, colour);
        }
        // Diagonals.
        0x2571..=0x2573 => {
            if u != 0x2572 {
                s.line((x + w, y), (x, y + h), light, colour);
            }
            if u != 0x2571 {
                s.line((x, y), (x + w, y + h), light, colour);
            }
        }
        // Upper half, lower eighths, full block.
        0x2580 => rect(s, x, y, x + w, (y + h / 2.0).round()),
        0x2581..=0x2588 => {
            let eighths = (u - 0x2580) as f32;
            rect(s, x, (y + h - h * eighths / 8.0).round(), x + w, y + h);
        }
        // Left eighths, from seven down to one.
        0x2589..=0x258F => {
            let eighths = (0x2590 - u) as f32;
            rect(s, x, y, (x + w * eighths / 8.0).round(), y + h);
        }
        0x2590 => rect(s, (x + w / 2.0).round(), y, x + w, y + h),
        // Shades: the colour at a quarter, half and three quarters.
        0x2591..=0x2593 => {
            let alpha = (u - 0x2590) as f32 / 4.0;
            s.rect(cell, colour.with_alpha(alpha), 0.0);
        }
        0x2594 => rect(s, x, y, x + w, (y + h / 8.0).round()),
        0x2595 => rect(s, (x + w * 7.0 / 8.0).round(), y, x + w, y + h),
        // Quadrants: upper left, upper right, lower left, lower right.
        0x2596..=0x259F => {
            let quads: [u8; 10] = [0b0010, 0b0001, 0b1000, 0b1011, 0b1001, 0b1110, 0b1101, 0b0100, 0b0110, 0b0111];
            let q = quads[(u - 0x2596) as usize];
            let (mx, my) = ((x + w / 2.0).round(), (y + h / 2.0).round());
            if q & 0b1000 != 0 {
                rect(s, x, y, mx, my);
            }
            if q & 0b0100 != 0 {
                rect(s, mx, y, x + w, my);
            }
            if q & 0b0010 != 0 {
                rect(s, x, my, mx, y + h);
            }
            if q & 0b0001 != 0 {
                rect(s, mx, my, x + w, y + h);
            }
        }
        // Braille: two columns of four dots, bit n for dot n+1.
        0x2800..=0x28FF => {
            let bits = u - 0x2800;
            let dot = (w / 4.0).round().max(1.0);
            let places = [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)];
            for (bit, (col, row)) in places.iter().enumerate() {
                if bits & (1 << bit) != 0 {
                    let px = (x + w * (1.0 + 2.0 * *col as f32) / 4.0 - dot / 2.0).round();
                    let py = (y + h * (1.0 + 2.0 * *row as f32) / 8.0 - dot / 2.0).round();
                    s.rect(Rect::new(px, py, dot, dot), colour, dot / 2.0);
                }
            }
        }
        // Powerline: solid triangles and their outlines, pointing right and left.
        0xE0B0 => s.triangle([(x, y), (x + w, y + h / 2.0), (x, y + h)], colour),
        0xE0B2 => s.triangle([(x + w, y), (x, y + h / 2.0), (x + w, y + h)], colour),
        0xE0B1 => {
            s.line((x, y), (x + w, y + h / 2.0), light, colour);
            s.line((x + w, y + h / 2.0), (x, y + h), light, colour);
        }
        0xE0B3 => {
            s.line((x + w, y), (x, y + h / 2.0), light, colour);
            s.line((x, y + h / 2.0), (x + w, y + h), light, colour);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests;
