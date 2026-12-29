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

#[derive(Default)]
pub(super) struct Checked {
    clear: Rgba,
    layers: Vec<Layer>,
    areas: Vec<Area>,
}

impl Checked {
    fn update(&mut self, scene: &Scene) {
        if self.clear != scene.clear || self.layers != scene.backdrops {
            self.clear = scene.clear;
            self.layers.clone_from(&scene.backdrops);
            self.areas.clear();
        }
        self.areas.retain(|a| scene.reading.contains(a));
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Area {
    rect: Rect,
    text: Rgba,
    base: Option<Rgba>,
    node: Option<crate::model::blocks::NodeId>,
    end: usize,
}

impl Scene {
    pub(in crate::ui) fn read_area(&mut self, rect: Rect, text: Rgba, base: Option<Rgba>) {
        let Some(rect) = self.clip_now().map_or(Some(rect), |clip| super::scene::clip(rect, clip)) else { return };
        if rect.w > 0. && rect.h > 0. {
            self.reading.push(Area { rect, text, base, node: self.drawing.clone(), end: self.backdrops.len() });
        }
    }

    /// Record only layout paint. Program backgrounds and selections from
    /// earlier panes can otherwise leak into a transparent overlay's sample.
    pub(in crate::ui) fn record_layers(&mut self, range: std::ops::Range<usize>) {
        let clip = self.clip_now();
        for index in range {
            let item = &self.items[index];
            let (rect, corners) = match item {
                Item::Rect { rect, radius, .. } => (*rect, [*radius; 4]),
                Item::Paint(p) => (p.rect, p.corners),
                _ => continue,
            };
            let blur = match item {
                Item::Paint(p) if matches!(p.ink, Ink::Frost(_)) => {
                    let Ink::Frost(slot) = p.ink else { unreachable!() };
                    self.items[..index].iter().rev().find_map(|item| match item {
                        Item::Snapshot(r) => Some(r[slot]),
                        _ => None,
                    })
                }
                _ => None,
            };
            self.backdrops.push(Layer { rect, corners, clip, item: item.clone(), blur });
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Layer {
    rect: Rect,
    corners: [f32; 4],
    clip: Option<Rect>,
    item: Item,
    blur: Option<f32>,
}

impl Layer {
    fn covers(&self, x: f32, y: f32) -> bool {
        let r = self.rect;
        if !r.contains(x, y) || self.clip.is_some_and(|c| !c.contains(x, y)) {
            return false;
        }
        let dx = x - r.x;
        let dy = y - r.y;
        let corner = match (dx < r.w / 2., dy < r.h / 2.) {
            (true, true) => 0,
            (false, true) => 1,
            (false, false) => 2,
            (true, false) => 3,
        };
        let radius = self.corners[corner].min(r.w.min(r.h) / 2.);
        let a = (radius - dx.min(r.w - dx)).max(0.);
        let b = (radius - dy.min(r.h - dy)).max(0.);
        a * a + b * b <= radius * radius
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
        if !self.selected() || !w.win().layout.check_contrast || self.waiting() || scene.clear.a != 255 {
            return false;
        }
        self.checked_contrast.update(scene);
        for area in &scene.reading {
            if self.checked_contrast.areas.contains(area) {
                continue;
            }
            self.checked_contrast.areas.push(area.clone());
            if area.hard_to_read(scene) {
                return w.warn_contrast();
            }
        }
        false
    }
}

impl Area {
    fn hard_to_read(&self, scene: &Scene) -> bool {
        let rect = self.rect;
        let mut pixels = vec![scene.clear; (SIDE * SIDE) as usize];
        for layer in &scene.backdrops[..self.end] {
            if super::scene::clip(rect, layer.rect).is_none() {
                continue;
            }
            let blurred = layer.blur.map(|radius| frost(&pixels, rect, radius));
            for (i, back) in pixels.iter_mut().enumerate() {
                let x = rect.x + (i as u32 % SIDE) as f32 * rect.w / SIDE as f32 + rect.w / (2. * SIDE as f32);
                let y = rect.y + (i as u32 / SIDE) as f32 * rect.h / SIDE as f32 + rect.h / (2. * SIDE as f32);
                if !layer.covers(x, y) {
                    continue;
                }
                *back = match &layer.item {
                    Item::Rect { fill, .. } => over(*fill, *back),
                    Item::Paint(p) => match &blurred {
                        Some(snapshot) => snapshot[i],
                        None => sample(p, x - p.rect.x, y - p.rect.y, *back),
                    },
                    _ => *back,
                }
            }
        }
        let low = pixels
            .iter()
            .filter(|&&c| {
                let back = self.base.map_or(c, |base| over(base, c));
                contrast(over(self.text, back), back) < MIN_CONTRAST
            })
            .count();
        low > pixels.len() / 4
    }
}

/// Approximate the GPU's backdrop blur on the contrast sampling grid.
fn frost(pixels: &[Rgba], rect: Rect, radius: f32) -> Vec<Rgba> {
    let side = SIDE as i32;
    let step = |n: f32| (radius * SIDE as f32 / n).round().min(SIDE as f32) as i32;
    let (dx, dy) = (step(rect.w), step(rect.h));
    let clamp = |n: i32| n.clamp(0, side - 1);
    (0..side * side)
        .map(|i| {
            let (mut red, mut green, mut blue) = (0u16, 0u16, 0u16);
            for y in [-dy, 0, dy] {
                for x in [-dx, 0, dx] {
                    let p = pixels[(clamp(i / side + y) * side + clamp(i % side + x)) as usize];
                    red += u16::from(p.r);
                    green += u16::from(p.g);
                    blue += u16::from(p.b);
                }
            }
            Rgba::rgb((red / 9) as u8, (green / 9) as u8, (blue / 9) as u8)
        })
        .collect()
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

#[test]
fn clipped_or_rounded_white_does_not_cover_black() {
    let white = Rgba::rgb(255, 255, 255);
    let bounds = Rect::new(0., 0., 100., 100.);
    for clip in [true, false] {
        let mut scene = Scene { clear: Rgba::rgb(0, 0, 0), ..Default::default() };
        if clip {
            scene.items.push(Item::Clip(Some(Rect::new(50., 50., 40., 40.))));
        }
        scene.rect(bounds, white, 50.);
        scene.record_layers(scene.items.len() - 1..scene.items.len());
        scene.items.push(Item::Clip(None));
        scene.read_area(Rect::new(0., 0., 10., 10.), white, None);
        assert!(!scene.reading[0].hard_to_read(&scene));
    }
}

#[test]
fn contrast_requires_more_than_a_quarter_of_the_gradient() {
    let black = Rgba::rgb(0, 0, 0);
    let white = Rgba::rgb(255, 255, 255);
    for (edge, low) in [(0.25, false), (0.28125, true)] {
        let gradient = Gradient {
            shape: Shape::Linear(90.),
            opacity: 1.,
            stops: vec![(0., white), (edge, white), (edge, black), (1., black)],
        };
        let rect = Rect::new(0., 0., 32., 32.);
        let mut scene = Scene { clear: black, ..Default::default() };
        scene.items.push(Item::Paint(std::sync::Arc::new(Painted {
            rect,
            corners: [0.; 4],
            texture: None,
            ink: Ink::Layer(std::sync::Arc::new(Paint::Gradient(gradient))),
        })));
        scene.record_layers(0..1);
        scene.read_area(rect, white, None);
        assert_eq!(scene.reading[0].hard_to_read(&scene), low);
    }
}
