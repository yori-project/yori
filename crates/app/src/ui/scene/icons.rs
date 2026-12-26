//! The window's icons: simple strokes on a 24-unit grid, scaled to their
//! size (client.md, Icons), a program's mark, the settings cog and the
//! settings sections' glyphs. Its own module as the marks the strip, bars
//! and cards draw alike.

use super::item::Item;
use super::{Look, Scene};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::ui::text::Fonts;

/// A speaker, `size` square from `(x, y)`: the tab's echo mark, drawn as
/// strokes like the strip's other icons: its body, its cone, and two waves.
pub(super) fn speaker(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = crate::ui::files::STROKE;
    let at = |(px, py): (f32, f32)| (x + px * k, y + py * k);
    let body = [(3.0, 9.0), (7.5, 9.0), (13.0, 4.5), (13.0, 19.5), (7.5, 15.0), (3.0, 15.0)];
    for (i, from) in body.iter().enumerate() {
        s.line(at(*from), at(body[(i + 1) % body.len()]), stroke, colour);
    }
    for wave in [[(16.5, 9.0), (18.0, 12.0), (16.5, 15.0)], [(19.5, 6.0), (22.0, 12.0), (19.5, 18.0)]] {
        s.line(at(wave[0]), at(wave[1]), stroke, colour);
        s.line(at(wave[1]), at(wave[2]), stroke, colour);
    }
}

pub(crate) fn magnifier(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = crate::ui::files::STROKE;
    // A ring: circle at (11, 11) r 7.
    let (cx, cy, r) = (x + 11.0 * k, y + 11.0 * k, 7.0 * k);
    s.boxed(
        Rect::new(cx - r - stroke / 2.0, cy - r - stroke / 2.0, 2.0 * r + stroke, 2.0 * r + stroke),
        Rgba::default(),
        colour,
        stroke,
        r + stroke / 2.0,
    );
    s.line((x + 20.0 * k, y + 20.0 * k), (x + 16.5 * k, y + 16.5 * k), stroke, colour);
}

/// A catalog program's mark: its SVG mark where it has one, filling `r`, at its
/// square's alpha; otherwise our own: its letters, semibold and centred, on a
/// rounded square in its colours, as the Workspace board's placeholders (16 px:
/// radius 4, letters 9 px; 12 px: radius 3, 8 px; two letters 2 px smaller).
pub(crate) fn mark(s: &mut Scene, fonts: &mut Fonts, look: &Look, mark: &crate::model::catalog::Mark, r: Rect) {
    if let Some(svg) = &mark.icon {
        let alpha = f32::from(mark.background.a) / 255.0;
        s.items.push(Item::Svg { rect: r, svg: svg.clone(), dulled: mark.dulled, alpha });
        return;
    }
    // No mark file: our own glyph, a four-point spark in the program's
    // catalog colour, where the letters on a square were.
    let _ = (fonts, look);
    spark(s, r, mark.background);
}

/// A four-point spark, stroked, filling `r`: an agent with no mark file.
fn spark(s: &mut Scene, r: Rect, colour: Rgba) {
    let k = r.w.min(r.h) / 24.0;
    let (x, y) = (r.x + (r.w - 24.0 * k) / 2.0, r.y + (r.h - 24.0 * k) / 2.0);
    let at = |(px, py): (f32, f32)| (x + px * k, y + py * k);
    // Its outline: each point, then the waist between it and the next.
    let points =
        [(12.0, 2.0), (14.2, 9.8), (22.0, 12.0), (14.2, 14.2), (12.0, 22.0), (9.8, 14.2), (2.0, 12.0), (9.8, 9.8)];
    for i in 0..points.len() {
        s.line(at(points[i]), at(points[(i + 1) % points.len()]), crate::ui::files::STROKE, colour);
    }
}

/// Settings: a gear, a toothed wheel round a hole, stroked
/// as the sidebar's icons are, centred on `(cx, cy)`.
pub(crate) fn cog(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = crate::ui::files::STROKE;
    // Eight teeth: each a flat top at the outer radius, the wheel's rim at
    // the inner one between them.
    let (outer, inner) = (10.5 * k, 7.5 * k);
    let mut points: Vec<(f32, f32)> = Vec::new();
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        for (r, da) in [(inner, -0.30), (outer, -0.17), (outer, 0.17), (inner, 0.30)] {
            let t = a + da;
            points.push((cx + r * t.cos(), cy + r * t.sin()));
        }
    }
    for i in 0..points.len() {
        s.line(points[i], points[(i + 1) % points.len()], stroke, colour);
    }
    let r = 3.0 * k;
    s.boxed(
        Rect::new(cx - r - stroke / 2.0, cy - r - stroke / 2.0, 2.0 * r + stroke, 2.0 * r + stroke),
        Rgba::default(),
        colour,
        stroke,
        r + stroke / 2.0,
    );
}

/// `◎`, the settings' General: a ring round a smaller one, `size` square
/// from `(x, y)`.
pub(crate) fn rings(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let centre = (x + 12.0 * k, y + 12.0 * k);
    ring(s, centre, 8.5 * k, colour);
    ring(s, centre, 4.0 * k, colour);
}

/// A globe, the language's: a ring, its equator and one meridian's two sides.
pub(crate) fn globe(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let (cx, cy, r) = (x + 12.0 * k, y + 12.0 * k, 9.5 * k);
    let stroke = crate::ui::files::STROKE;
    ring(s, (cx, cy), r, colour);
    s.line((cx - r, cy), (cx + r, cy), stroke, colour);
    let meridian = |side: f32, i: usize| {
        let a = std::f32::consts::PI * i as f32 / MERIDIAN_STEPS as f32;
        (cx + side * r * 0.45 * a.sin(), cy - r * a.cos())
    };
    for side in [-1.0, 1.0] {
        for i in 0..MERIDIAN_STEPS {
            s.line(meridian(side, i), meridian(side, i + 1), stroke, colour);
        }
    }
}

/// `◐`, the settings' Appearance: a ring, its left half filled.
pub(crate) fn half_disc(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let (cx, cy, r) = (x + 12.0 * k, y + 12.0 * k, 8.5 * k);
    // The half from the bottom round the left to the top, a fan of
    // triangles from the middle.
    let point = |i: usize| {
        let a = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / HALF_DISC_STEPS as f32;
        (cx + r * a.cos(), cy + r * a.sin())
    };
    for i in 0..HALF_DISC_STEPS {
        s.triangle([(cx, cy), point(i), point(i + 1)], colour);
    }
    ring(s, (cx, cy), r, colour);
}

/// How many triangles fill the half disc: smooth at the sizes it is drawn.
const HALF_DISC_STEPS: usize = 16;
/// How many lines each side of the globe's meridian is.
const MERIDIAN_STEPS: usize = 8;

/// `♪`, the settings' Agents & sounds: a note, its round head filled at
/// the bottom left, its stem up from the head's right and its flag.
pub(crate) fn note(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = crate::ui::files::STROKE;
    let at = |(px, py): (f32, f32)| (x + px * k, y + py * k);
    let head = 3.5 * k;
    let (hx, hy) = at((9.0, 17.5));
    s.rect(Rect::new(hx - head, hy - head, 2.0 * head, 2.0 * head), colour, head);
    s.line(at((12.5, 17.5)), at((12.5, 4.0)), stroke, colour);
    let flag = [(12.5, 4.0), (16.5, 6.5), (18.0, 10.0), (16.5, 13.0)];
    for pair in flag.windows(2) {
        s.line(at(pair[0]), at(pair[1]), stroke, colour);
    }
}

/// `▭`, the settings' Machines: a rectangle wider than it is tall.
pub(crate) fn screen(s: &mut Scene, x: f32, y: f32, size: f32, colour: Rgba) {
    let k = size / 24.0;
    let stroke = crate::ui::files::STROKE;
    s.boxed(Rect::new(x + 3.0 * k, y + 7.0 * k, 18.0 * k, 10.0 * k), Rgba::default(), colour, stroke, 1.5 * k);
}

/// A ring of radius `r` about `(cx, cy)`, in the icons' one stroke.
fn ring(s: &mut Scene, (cx, cy): (f32, f32), r: f32, colour: Rgba) {
    let stroke = crate::ui::files::STROKE;
    let outer = r + stroke / 2.0;
    s.boxed(Rect::new(cx - outer, cy - outer, 2.0 * outer, 2.0 * outer), Rgba::default(), colour, stroke, outer);
}
