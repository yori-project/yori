//! Sample the same layers in the same order as the scene, before a program
//! adds any of its own colours. Translucent windows have an unknown backdrop.
use super::{
    dressed::Dressing,
    gpu::paint::placement,
    scene::{Ink, Item, Painted, Scene, over},
};
use crate::model::{
    layout::Rect,
    look::{Fit, Gradient, Paint, Picture, Shape},
    member_colour::contrast,
    theme::Rgba,
    workspace::Workspace,
};

pub(super) const SIDE: u32 = 32;
const MIN_CONTRAST: f32 = 3.;

#[derive(Clone, Debug)]
pub(super) struct Area {
    rect: Rect,
    text: Rgba,
    base: Option<Rgba>,
    end: usize,
}

impl Scene {
    pub(in crate::ui) fn read_area(&mut self, rect: Rect, text: Rgba, base: Option<Rgba>) {
        if rect.w > 0. && rect.h > 0. {
            self.reading.push(Area { rect, text, base, end: self.items.len() });
        }
    }
}

impl super::App {
    pub(super) fn check_text(&mut self, scene: &Scene) {
        if let Some(ui) = self.wins.get_mut(&self.ui_current)
            && ui.dressing.check_text(scene, &mut self.workspace)
        {
            self.redraw_all();
        }
    }
}

impl Dressing {
    pub(in crate::ui) fn check_text(&mut self, scene: &Scene, w: &mut Workspace) -> bool {
        if !self.selected() || self.checked_contrast || self.waiting() || scene.reading.is_empty() {
            return false;
        }
        self.checked_contrast = true;
        scene.clear.a == 255 && scene.reading.iter().any(|area| area.hard_to_read(scene)) && w.warn_contrast()
    }
}

impl Area {
    fn layers<'a>(&self, scene: &'a Scene) -> Vec<&'a Item> {
        let rect = self.rect;
        scene.items[..self.end.min(scene.items.len())]
            .iter()
            .filter(|item| {
                let r = match item {
                    Item::Rect { rect, .. } => rect,
                    Item::Paint(p) => &p.rect,
                    _ => return false,
                };
                r.x < rect.right() && r.right() > rect.x && r.y < rect.bottom() && r.bottom() > rect.y
            })
            .collect()
    }

    fn hard_to_read(&self, scene: &Scene) -> bool {
        let rect = self.rect;
        let layers = self.layers(scene);
        let mut low = 0;
        for row in 0..SIDE {
            for col in 0..SIDE {
                let x = rect.x + (col as f32 + 0.5) * rect.w / SIDE as f32;
                let y = rect.y + (row as f32 + 0.5) * rect.h / SIDE as f32;
                let mut back = scene.clear;
                for item in &layers {
                    back = match item {
                        Item::Rect { rect, fill, .. } if rect.contains(x, y) => over(*fill, back),
                        Item::Paint(p) if p.rect.contains(x, y) => sample(p, x - p.rect.x, y - p.rect.y, back),
                        _ => back,
                    };
                }
                if let Some(base) = self.base {
                    back = over(base, back)
                }
                if contrast(over(self.text, back), back) < MIN_CONTRAST {
                    low += 1;
                }
            }
        }
        low > SIDE * SIDE / 4
    }
}

fn sample(layer: &Painted, x: f32, y: f32, back: Rgba) -> Rgba {
    let Ink::Layer(paint) = &layer.ink else { return back };
    match paint.as_ref() {
        Paint::Color(c) => over(*c, back),
        Paint::Gradient(g) => gradient(g, position(g, layer.rect, x, y), back),
        Paint::Image(picture) => image(layer, picture, x, y).map_or(back, |c| over(c, back)),
    }
}

fn position(g: &Gradient<Rgba>, r: Rect, x: f32, y: f32) -> f32 {
    match g.shape {
        Shape::Linear(angle) => {
            let (dx, cos) = angle.to_radians().sin_cos();
            0.5 + ((x - r.w / 2.) * dx - (y - r.h / 2.) * cos) / (r.w * dx.abs() + r.h * cos.abs())
        }
        Shape::Radial { from, radius } => {
            let (a, b) = (from[0] * r.w, from[1] * r.h);
            (x - a).hypot(y - b) / (radius * a.max(r.w - a).hypot(b.max(r.h - b)))
        }
    }
}

fn gradient(g: &Gradient<Rgba>, t: f32, back: Rgba) -> Rgba {
    let hi = g.stops.partition_point(|(p, _)| *p <= t);
    let (a, first) = g.stops[hi.saturating_sub(1)];
    let (b, last) = g.stops[hi.min(g.stops.len() - 1)];
    let fraction = if b > a { (t - a) / (b - a) } else { 0. };
    let start = over(first.with_alpha(g.opacity), back);
    let end = over(last.with_alpha(g.opacity), back);
    over(Rgba { a: (255. * fraction).round() as u8, ..end }, start)
}

fn image(layer: &Painted, p: &Picture, x: f32, y: f32) -> Option<Rgba> {
    let texture = layer.texture.as_ref()?.upgrade()?;
    let [left, top, w, h] = placement(p, texture.original, [layer.rect.w, layer.rect.h]);
    let index = |t: f32| {
        let t = if p.fit == Fit::Tile { t.rem_euclid(1.) } else { t };
        (0.0..1.0).contains(&t).then_some((t * SIDE as f32) as u32)
    };
    let [r, g, b, a] = texture.sample[(index((x - left) / w)?, index((y - top) / h)?)].0;
    let channel = |v: u8| (v as f32 * 255. / a.max(1) as f32).round() as u8;
    Some(Rgba { r: channel(r), g: channel(g), b: channel(b), a }.with_alpha(p.opacity))
}
