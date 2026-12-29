//! A scene turned into the pipeline's instances: each rectangle, line and
//! triangle, and each glyph and SVG mark placed in the atlas on whole
//! device pixels. Its own module as the work between a scene and the GPU.

use super::atlas::{ATLAS, GlyphKey, Placed, Slot};
use super::paint::{Draw, View};
use super::{Gpu, Instance, NO_CLIP};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::ui::scene::{Item, Scene};
use crate::ui::text::{FontId, Fonts, Shaped};

struct Batch<'a> {
    out: Vec<Instance>,
    draws: Vec<(u32, Draw)>,
    area: [f32; 4],
    fonts: &'a mut Fonts,
    view: &'a View,
}

struct Run {
    origin: [f32; 2],
    size: f32,
    colour: Rgba,
}

impl Gpu {
    /// This evicts lookups. Vacated shelf space stays in the fixed-size texture until its next restart.
    pub(in crate::ui) fn remove_faces(&mut self, ids: &std::collections::HashSet<crate::ui::text::FontId>) {
        self.atlas.packer.glyphs.retain(|key, _| !matches!(key,GlyphKey::Glyph(id,..) if ids.contains(id)));
    }
    /// Turn `scene` into instances at `scale` device pixels per logical
    /// one, shifted by `offset` (logical) so one pane can be drawn alone.
    /// Surface and paint draws split the ordinary instances at their index.
    pub(super) fn instances(
        &mut self,
        scene: &Scene,
        fonts: &mut Fonts,
        view: &View,
    ) -> (Vec<Instance>, Vec<(u32, Draw)>) {
        let mut batch =
            Batch { out: Vec::with_capacity(scene.items.len()), draws: Vec::new(), area: NO_CLIP, fonts, view };
        self.begin_paint(scene, view);
        for item in &scene.items {
            self.push_item(&mut batch, item);
        }
        self.finish_paint(view, &mut batch.draws);
        (batch.out, batch.draws)
    }

    fn push_item(&mut self, batch: &mut Batch, item: &Item) {
        let view = batch.view;
        let (scale, offset) = (view.scale, view.offset);
        let (out, draws, area) = (&mut batch.out, &mut batch.draws, batch.area);
        let px = |v: f32, o: f32| (v - o) * scale;
        match item {
            Item::Snapshot(radii) => draws.push((out.len() as u32, Draw::Snapshot(radii.map(|r| r * scale)))),
            Item::Paint(p) => draws.extend(self.paint(p, view, area).map(|draw| (out.len() as u32, draw))),
            Item::Clip(c) => batch.area = view.clip(*c),
            Item::Rect { rect, fill, border, border_width, radius } => {
                let stroke = Border { colour: *border, width: *border_width * scale };
                out.push(rectangle(view.rect(*rect), *fill, stroke, radius * scale, area));
            }
            Item::Line { from, to, width, colour } => {
                let (a, b) = ([px(from.0, offset.0), px(from.1, offset.1)], [px(to.0, offset.0), px(to.1, offset.1)]);
                out.push(line(a, b, width * scale, *colour, area));
            }
            Item::Text { x, baseline, face, size, spacing, colour, text } => {
                let shaped = batch.fonts.shape(*face, *size, *spacing, text.text());
                let origin = [px(*x, offset.0), px(*baseline, offset.1).round()];
                self.push_run(batch, &shaped, Run { origin, size: *size, colour: *colour });
            }
            Item::Glyph { x, baseline, font, glyph, size, colour, clip } => {
                let (gx, gy) = (px(*x, offset.0).round(), px(*baseline, offset.1).round());
                self.glyph(out, batch.fonts, *font, *glyph, size * scale, gx, gy, *colour, view.clip(*clip));
            }
            Item::Svg { rect, svg, dulled, alpha } => {
                self.push_svg(out, *rect, svg, (*dulled, *alpha), (scale, offset, area));
            }
            Item::Surface { id, rect, radius } => {
                push_surface(out, draws, (*id, *rect, *radius), (scale, offset, area));
            }
            Item::Triangle { points, colour } => push_triangle(out, *points, *colour, (scale, offset, area)),
        }
    }

    fn push_run(&mut self, batch: &mut Batch, shaped: &Shaped, run: Run) {
        let scale = batch.view.scale;
        let [x, y] = run.origin;
        // A fallback glyph can have both a different font and a different scale.
        for g in &shaped.glyphs {
            self.glyph(
                &mut batch.out,
                batch.fonts,
                g.font,
                g.id,
                run.size * g.scale * scale,
                (x + g.x * scale).round(),
                (y + g.y * scale).round(),
                run.colour,
                batch.area,
            );
        }
    }

    fn push_svg(
        &mut self,
        out: &mut Vec<Instance>,
        rect: Rect,
        svg: &crate::model::icon::Icon,
        style: (bool, f32),
        view: (f32, (f32, f32), [f32; 4]),
    ) {
        let (dulled, alpha) = style;
        let (scale, offset, clip) = view;
        let (x, y, w, h) = device_box(rect, scale, offset);
        let (rw, rh) = raster_size(w, h);
        let Some(p) = self.place_mark(svg, rw, rh, dulled) else { return };
        let smooth = if (rw, rh) == (w, h) { 0.0 } else { 1.0 };
        let k = 1.0 / ATLAS as f32;
        out.push(Instance {
            rect: [x, y, w as f32, h as f32],
            fill: [1.0, 1.0, 1.0, alpha],
            border: [0.0; 4],
            extra: [p.u as f32 * k, p.v as f32 * k, (p.u + p.w) as f32 * k, (p.v + p.h) as f32 * k],
            params: [0.0, 0.0, 3.0, smooth],
            clip,
        });
    }

    #[allow(clippy::too_many_arguments)] // one glyph: what, where, how big and its colour
    fn glyph(
        &mut self,
        out: &mut Vec<Instance>,
        fonts: &mut Fonts,
        font: FontId,
        glyph: u16,
        size: f32,
        x: f32,
        y: f32,
        colour: Rgba,
        clip: [f32; 4],
    ) {
        let Some(p) = self.place(fonts, font, glyph, size) else { return };
        let k = 1.0 / ATLAS as f32;
        out.push(Instance {
            rect: [x + p.left as f32, y - p.top as f32, p.w as f32, p.h as f32],
            fill: modulation(p, colour).to_f32(),
            border: [0.0; 4],
            extra: [p.u as f32 * k, p.v as f32 * k, (p.u + p.w) as f32 * k, (p.v + p.h) as f32 * k],
            params: [0.0, 0.0, if p.colour { 3.0 } else { 1.0 }, 0.0],
            clip,
        });
    }

    /// Where `svg` at `w` × `h` device pixels is in the atlas, rasterising
    /// it the first time.
    fn place_mark(&mut self, svg: &crate::model::icon::Icon, w: u32, h: u32, dulled: bool) -> Option<Placed> {
        let next = self.mark_ids.len() as u32;
        let id = *self.mark_ids.entry(svg.name().to_string()).or_insert(next);
        let key = GlyphKey::Mark(id, w, h, dulled);
        if let Some(known) = self.atlas.packer.lookup(key) {
            return known;
        }
        if w == 0 || h == 0 {
            self.atlas.packer.set(key, Slot::Blank);
            return None;
        }
        // Its place first: a mark the atlas has no room for isn't rasterised.
        let (u, v) = self.atlas.packer.reserve(key, w, h)?;
        let Some(rgba) = svg.rasterise(w, h, dulled) else {
            self.atlas.packer.set(key, Slot::Blank);
            return None;
        };
        self.upload(u, v, w, h, &rgba);
        let placed = Placed { left: 0, top: 0, w, h, u, v, colour: true };
        self.atlas.packer.set(key, Slot::Placed(placed));
        Some(placed)
    }

    /// Write `rgba`, `w` × `h` pixels, into the atlas at (`u`, `v`).
    fn upload(&self, u: u32, v: u32, w: u32, h: u32, rgba: &[u8]) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.atlas.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: u, y: v, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    /// Where glyph `glyph` of `font` at `size` is in the atlas, rasterising it the first time.
    fn place(&mut self, fonts: &mut Fonts, font: FontId, glyph: u16, size: f32) -> Option<Placed> {
        let key = GlyphKey::Glyph(font, glyph, (size * 4.0).round() as u32);
        if let Some(known) = self.atlas.packer.lookup(key) {
            return known;
        }
        let mask = fonts.rasterise(font, glyph, size).filter(|m| m.width > 0 && m.height > 0);
        let Some(mask) = mask else {
            self.atlas.packer.set(key, Slot::Blank);
            return None;
        };
        let (w, h) = (mask.width, mask.height);
        let (u, v) = self.atlas.packer.reserve(key, w, h)?;
        // Text is coverage in alpha (white above it); emoji their own pixels.
        let rgba: Vec<u8> =
            if mask.colour { mask.data } else { mask.data.iter().flat_map(|&a| [255, 255, 255, a]).collect() };
        self.upload(u, v, w, h, &rgba);
        let placed = Placed { left: mask.left, top: mask.top, w, h, u, v, colour: mask.colour };
        self.atlas.packer.set(key, Slot::Placed(placed));
        Some(placed)
    }
}

/// A rectangle on whole device pixels.
/// Where an SVG mark's logical box `rect` goes at `scale`, shifted by
/// `offset`: its corner on whole device pixels and its size the box's at
/// this scale, rounded (the same wherever it is), so the mark is drawn as
/// rasterised, unscaled.
pub(super) fn device_box(rect: Rect, scale: f32, offset: (f32, f32)) -> (f32, f32, u32, u32) {
    let x = ((rect.x - offset.0) * scale).round();
    let y = ((rect.y - offset.1) * scale).round();
    let w = (rect.w * scale).round().max(0.0) as u32;
    let h = (rect.h * scale).round().max(0.0) as u32;
    (x, y, w, h)
}

/// The largest a mark is rasterised, in device pixels: a picture filling a
/// dense display still leaves the atlas room for the frame's glyphs.
const MARK_MOST: (u32, u32) = (1536, 1280);

/// The size a mark drawn `w` × `h` device pixels is rasterised at: that
/// size, or its shape within [`MARK_MOST`], drawn scaled up.
pub(super) fn raster_size(w: u32, h: u32) -> (u32, u32) {
    let k = (MARK_MOST.0 as f32 / w.max(1) as f32).min(MARK_MOST.1 as f32 / h.max(1) as f32);
    if k >= 1.0 {
        return (w, h);
    }
    let side = |v: u32| ((v as f32 * k).round() as u32).max(1);
    (side(w), side(h))
}

impl View {
    fn rect(&self, rect: Rect) -> Rect {
        let (x, y) = self.offset;
        snap(Rect::new((rect.x - x) * self.scale, (rect.y - y) * self.scale, rect.w * self.scale, rect.h * self.scale))
    }

    fn clip(&self, clip: Option<Rect>) -> [f32; 4] {
        let Some(c) = clip else { return NO_CLIP };
        let r = self.rect(c);
        [r.x, r.y, r.x + r.w, r.y + r.h]
    }
}

struct Border {
    colour: Rgba,
    width: f32,
}

fn rectangle(r: Rect, fill: Rgba, border: Border, radius: f32, clip: [f32; 4]) -> Instance {
    let Border { colour, width } = border;
    let width = if width > 0.0 { width.max(1.) } else { 0. };
    Instance {
        rect: [r.x, r.y, r.w, r.h],
        fill: fill.to_f32(),
        border: colour.to_f32(),
        extra: [0.; 4],
        params: [radius, width, 0., 0.],
        clip,
    }
}

fn line(a: [f32; 2], b: [f32; 2], w: f32, colour: Rgba, clip: [f32; 4]) -> Instance {
    let pad = w + 1.0;
    let r = Rect::new(
        a[0].min(b[0]) - pad,
        a[1].min(b[1]) - pad,
        (a[0] - b[0]).abs() + 2.0 * pad,
        (a[1] - b[1]).abs() + 2.0 * pad,
    );
    Instance {
        rect: [r.x, r.y, r.w, r.h],
        fill: colour.to_f32(),
        border: [0.0; 4],
        extra: [a[0], a[1], b[0], b[1]],
        params: [0.0, 0.0, 2.0, w],
        clip,
    }
}

fn snap(r: Rect) -> Rect {
    let (x, y) = (r.x.round(), r.y.round());
    Rect::new(x, y, (r.x + r.w).round() - x, (r.y + r.h).round() - y)
}

fn push_surface(
    out: &mut Vec<Instance>,
    draws: &mut Vec<(u32, Draw)>,
    surf: (u64, Rect, f32),
    view: (f32, (f32, f32), [f32; 4]),
) {
    let (id, rect, radius) = surf;
    let (scale, offset, clip) = view;
    let r = snap(Rect::new((rect.x - offset.0) * scale, (rect.y - offset.1) * scale, rect.w * scale, rect.h * scale));
    draws.push((out.len() as u32, Draw::Surface(id)));
    out.push(Instance {
        rect: [r.x, r.y, r.w, r.h],
        fill: [1.0, 1.0, 1.0, 1.0],
        border: [0.0; 4],
        extra: [0.0, 0.0, 1.0, 1.0],
        params: [radius * scale, 0.0, 3.0, 1.0],
        clip,
    });
}

fn push_triangle(out: &mut Vec<Instance>, points: [(f32, f32); 3], colour: Rgba, view: (f32, (f32, f32), [f32; 4])) {
    let (scale, offset, clip) = view;
    let p: Vec<(f32, f32)> = points.iter().map(|(x, y)| ((x - offset.0) * scale, (y - offset.1) * scale)).collect();
    let (x0, x1) = (p.iter().map(|q| q.0).fold(f32::MAX, f32::min), p.iter().map(|q| q.0).fold(f32::MIN, f32::max));
    let (y0, y1) = (p.iter().map(|q| q.1).fold(f32::MAX, f32::min), p.iter().map(|q| q.1).fold(f32::MIN, f32::max));
    out.push(Instance {
        rect: [x0 - 1.0, y0 - 1.0, x1 - x0 + 2.0, y1 - y0 + 2.0],
        fill: colour.to_f32(),
        border: [0.0; 4],
        extra: [p[0].0, p[0].1, p[1].0, p[1].1],
        params: [p[2].0, p[2].1, 4.0, 0.0],
        clip,
    });
}

fn modulation(mask: Placed, ink: Rgba) -> Rgba {
    if mask.colour { Rgba { a: ink.a, ..Rgba::rgb(255, 255, 255) } } else { ink }
}

#[test]
fn outline_ink_and_colour_masks_keep_their_own_rgb() {
    let mask = Placed { left: 0, top: 0, w: 1, h: 1, u: 0, v: 0, colour: false };
    let ink = Rgba { r: 4, g: 12, b: 100, a: 48 };
    assert_eq!(modulation(mask, ink), ink);
    assert_eq!(modulation(Placed { colour: true, ..mask }, ink), Rgba { a: ink.a, ..Rgba::rgb(255, 255, 255) });
}
