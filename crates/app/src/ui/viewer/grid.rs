//! The viewer's selections, carets and search matches count Unicode scalars.
use super::*;
use crate::model::theme::Rgba;

pub(super) struct Origin {
    pub x: f32,
    pub y: f32,
    pub baseline: f32,
}

pub(super) fn span(c: &mut Canvas, piece: &str, origin: Origin, colour: Rgba) {
    let Origin { mut x, y, baseline: b } = origin;
    let (cw, ch) = c.look.cell;
    let size = c.look.mono_size;
    if c.fonts.set_id() == 0 {
        let spacing = cw - c.fonts.measure(Face::Mono, size, "M");
        c.s.items.push(Item::Text {
            x,
            baseline: b,
            face: Face::Mono,
            size,
            spacing,
            colour,
            text: c.look.show(Theirs::typed(piece)),
        });
        return;
    }
    let clip = c.s.clip_now();
    for range in crate::ui::text::clusters(piece) {
        let text = &piece[range];
        let cell = Rect::new(x, y, cw * text.chars().count() as f32, ch);
        x = cell.right();
        let Some(clip) = clip.map_or(Some(cell), |r| crate::ui::scene::clip(cell, r)) else { continue };
        let primary = c.fonts.face(Face::Mono);
        let Some(font) = c.fonts.cluster_font(primary, text, crate::ui::text::is_emoji(text, false)) else { continue };
        let (font, glyphs) = c.fonts.shape_selected(font, size, text);
        let (scale, mut pen) = c.fonts.fit_cluster(font, &glyphs, size, cell.w);
        for g in glyphs {
            c.s.items.push(Item::Glyph {
                x: cell.x + pen + g.dx * scale,
                baseline: b + g.dy * scale,
                font,
                glyph: g.id,
                size: size * scale,
                colour,
                clip: Some(clip),
            });
            pen += g.advance * scale;
        }
    }
}
