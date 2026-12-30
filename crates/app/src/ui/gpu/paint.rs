//! A second pipeline only for the layers the glyph pipeline cannot draw.
//! Stops are uniform across a layer. The colour of each pixel is chosen
//! at device resolution, even at a hard edge.
use super::{Gpu, blur::Blur};
use crate::model::layout::WindowId;
use crate::model::look::{Fit, Paint, Picture, Shape};
use crate::ui::scene::{Ink, Item, Painted};
use std::collections::{HashMap, HashSet};
mod motion;
mod uniforms;
use uniforms::Uniforms;

pub(super) enum Draw {
    Snapshot([f32; 2]),
    Surface(u64),
    Paint {
        erase: Option<wgpu::RenderPipeline>,
        fill: wgpu::RenderPipeline,
        bind: wgpu::BindGroup,
        offset: u32,
        picture: Option<usize>,
    },
}

pub(super) struct View {
    pub window: Option<WindowId>,
    pub scale: f32,
    pub offset: (f32, f32),
    pub viewport: [f32; 4],
    pub format: wgpu::TextureFormat,
}

#[derive(Default)]
pub(super) struct Pipelines {
    painting: HashSet<Option<WindowId>>,
    formats: HashMap<wgpu::TextureFormat, Pipeline>,
    pub(super) failed: bool,
    warned: bool,
    blur_generation: u64,
    blur: HashMap<wgpu::TextureFormat, Blur>,
}
struct Pipeline {
    pipeline: wgpu::RenderPipeline,
    erase: wgpu::RenderPipeline,
    add: wgpu::RenderPipeline,
    uniforms: Uniforms,
    edge: wgpu::Sampler,
    tile: wgpu::Sampler,
}

impl Pipelines {
    pub(super) fn backdrop(&self, format: wgpu::TextureFormat, draws: &[(u32, Draw)]) -> Option<&Blur> {
        if self.blur.is_empty() || !draws.iter().any(|(_, d)| matches!(d, Draw::Snapshot(_))) {
            return None;
        }
        self.blur.get(&format)
    }

    pub(super) fn select_blur(&mut self, view: &View, generation: u64) -> bool {
        self.blur.get_mut(&view.format).is_some_and(|blur| blur.select(generation))
    }

    fn prepare_blur(&mut self, device: &wgpu::Device, view: &View) -> Result<(), ()> {
        use std::collections::hash_map::Entry;
        // Keep the counter alive even when the last window releases its blur.
        self.blur_generation += 1;
        let generation = self.blur_generation;
        match self.blur.entry(view.format) {
            Entry::Occupied(mut entry) => entry.get_mut().resize(device, view, generation),
            Entry::Vacant(entry) => {
                entry.insert(super::checked(device, || Blur::new(device, view, generation))?);
                Ok(())
            }
        }
    }
}

impl Gpu {
    pub(in crate::ui) fn forget_window(&mut self, window: Option<WindowId>) {
        self.paint.blur.retain(|_, blur| blur.forget(window));
        self.paint.painting.remove(&window);
        if self.paint.painting.is_empty() {
            self.paint.formats.clear();
        }
    }

    pub(in crate::ui) fn slow_blur(&mut self) -> bool {
        if self.paint.warned || self.adapter.get_info().device_type != wgpu::DeviceType::Cpu {
            return false;
        }
        self.paint.warned = true;
        true
    }

    #[cfg(test)]
    pub(in crate::ui) fn layout_pipelines(&self) -> (usize, usize) {
        (self.paint.formats.len(), self.paint.blur.len())
    }

    pub(in crate::ui) fn paint_failed(&self) -> bool {
        self.paint.failed
    }

    pub(super) fn begin_paint(&mut self, scene: &crate::ui::scene::Scene, view: &View) {
        self.paint.failed = false;
        let count =
            if scene.painted > 0. { scene.items.iter().filter(|i| matches!(i, Item::Paint(_))).count() } else { 0 };
        let snapshots = scene.snapshots();
        if !snapshots && count == 0 {
            self.forget_window(view.window);
            return;
        }
        if !snapshots {
            self.paint.blur.retain(|_, blur| blur.forget(view.window));
        }
        self.paint.painting.insert(view.window);
        if snapshots && self.paint.prepare_blur(&self.device, view).is_err() {
            self.paint.failed = true;
            return;
        }
        if count == 0 {
            return;
        }
        let pipeline = match self.paint.formats.entry(view.format) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let Ok(p) = super::checked(&self.device, || Pipeline::new(&self.device, view.format)) else {
                    self.paint.failed = true;
                    return;
                };
                entry.insert(p)
            }
        };
        self.paint.failed = pipeline.uniforms.begin(&self.device, count).is_err();
    }

    pub(super) fn finish_paint(&mut self, view: &View, draws: &mut Vec<(u32, Draw)>) {
        if let Some(p) = self.paint.formats.get_mut(&view.format) {
            self.paint.failed |= p.uniforms.flush(&self.device, &self.queue).is_err();
        }
        if self.paint.failed {
            draws.retain(|(_, draw)| matches!(draw, Draw::Surface(_)));
        }
    }

    pub(super) fn paint(&mut self, p: &Painted, view: &View, clip: [f32; 4]) -> Option<Draw> {
        if self.paint.failed {
            return None;
        }
        let pipeline = self.paint.formats.get_mut(&view.format)?;
        let mut values = parameters(p, view, clip);
        let picture = p.texture.as_ref().and_then(std::sync::Weak::upgrade);
        let mut texture = &self.atlas.view;
        let mut sampler = &pipeline.edge;
        match &p.ink {
            Ink::Frost(slot) => texture = self.paint.blur.get(&view.format)?.output(*slot),
            Ink::Layer(layer) => match &**layer {
                Paint::Image(image) => {
                    let t = picture.as_ref()?;
                    texture = &t.view;
                    let rect = placement(image, t.original, [p.rect.w, p.rect.h]);
                    sampler = picture_parameters(
                        image,
                        rect.map(|v| v * view.scale),
                        &mut values,
                        &pipeline.edge,
                        &pipeline.tile,
                    );
                }
                Paint::Gradient(g) => gradient(g, &mut values),
                Paint::Color(c) => solid(&mut values, *c, 4.),
            },
            _ => {}
        }
        let Ok((bind, offset)) = pipeline.uniforms.add(&self.device, texture, sampler, &values) else {
            self.paint.failed = true;
            return None;
        };
        Some(pipeline.draw(&p.ink, bind, offset))
    }
}

fn picture_parameters<'a>(
    image: &Picture,
    rect: [f32; 4],
    values: &mut uniforms::Values,
    edge: &'a wgpu::Sampler,
    tile: &'a wgpu::Sampler,
) -> &'a wgpu::Sampler {
    values[3] = rect;
    values[4][1] = image.opacity;
    if image.fit == Fit::Tile {
        values[4][3] = 3.;
        tile
    } else {
        values[4][3] = 2.;
        edge
    }
}

fn parameters(p: &Painted, view: &View, clip: [f32; 4]) -> uniforms::Values {
    let mut values: uniforms::Values = bytemuck::Zeroable::zeroed();
    let r = p.rect;
    values[0] = [r.x - view.offset.0, r.y - view.offset.1, r.w, r.h].map(|x| x * view.scale);
    values[1] = clip;
    values[2] = view.viewport;
    values[4][1] = 1.;
    values[5] = p.corners.map(|r| r * view.scale);
    match p.ink {
        Ink::Border(b) => {
            values[4][0] = b.width * view.scale;
            solid(&mut values, b.color, 5.);
        }
        Ink::Shadow(s) => {
            values[3] = [s.offset[0], s.offset[1], s.blur, s.spread].map(|x| x * view.scale);
            solid(&mut values, s.color, 6.);
        }
        Ink::Frost(_) => values[4][3] = 7.,
        Ink::Layer(_) => {}
    }
    values
}

fn solid(values: &mut uniforms::Values, color: crate::model::theme::Rgba, kind: f32) {
    let [r, g, b, a] = color.to_f32();
    values[4][3] = kind;
    values[6] = [r * a, g * a, b * a, a];
}

fn gradient(g: &crate::model::look::Gradient<crate::model::theme::Rgba>, values: &mut [[f32; 4]]) {
    values[4][1] = g.opacity;
    values[4][2] = g.stops.len() as f32;
    values[3] = match g.shape {
        Shape::Linear(angle) => {
            let (x, y) = angle.to_radians().sin_cos();
            [x, -y, 0.0, 0.0]
        }
        Shape::Radial { from, radius } => {
            values[4][3] = 1.0;
            [from[0], from[1], radius, 0.0]
        }
    };
    for (i, (at, colour)) in g.stops.iter().enumerate() {
        let [r, g, b, a] = colour.to_f32();
        values[6 + 2 * i] = [r * a, g * a, b * a, a];
        values[7 + 2 * i][0] = *at;
    }
}

pub(in crate::ui) fn placement(image: &Picture, [w, h]: [f32; 2], [width, height]: [f32; 2]) -> [f32; 4] {
    let scale = match image.fit {
        Fit::Cover => (width / w).max(height / h),
        Fit::Contain => (width / w).min(height / h),
        Fit::Stretch => return [0., 0., width, height],
        Fit::Tile | Fit::Center => image.scale,
    };
    let (w, h) = (w * scale, h * scale);
    [(width - w) * image.anchor[0], (height - h) * image.anchor[1], w, h]
}

impl Pipeline {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("layout paint"),
            source: wgpu::ShaderSource::Wgsl(include_str!("paint.wgsl").into()),
        });
        let uniforms = Uniforms::new(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("paint"),
            bind_group_layouts: &[Some(&uniforms.layout)],
            ..Default::default()
        });
        let make = |entry, blend| {
            let target = wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL };
            layer_pipeline(device, &layout, &shader, entry, target)
        };
        let sampler = |mode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        use wgpu::BlendFactor::{One, OneMinusSrcAlpha, Zero};
        let blend = |src_factor, dst_factor| {
            let component = wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
            wgpu::BlendState { color: component, alpha: component }
        };
        Pipeline {
            pipeline: make("fs", wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            erase: make("coverage", blend(Zero, OneMinusSrcAlpha)),
            add: make("fs", blend(One, One)),
            uniforms,
            edge: sampler(wgpu::AddressMode::ClampToEdge),
            tile: sampler(wgpu::AddressMode::Repeat),
        }
    }

    fn draw(&self, ink: &Ink, bind: wgpu::BindGroup, offset: u32) -> Draw {
        let (erase, fill) = match ink {
            Ink::Frost(_) => (Some(self.erase.clone()), &self.add),
            _ => (None, &self.pipeline),
        };
        let picture = match ink {
            Ink::Layer(layer) => match &**layer {
                Paint::Image(image) => Some(image.position),
                _ => None,
            },
            _ => None,
        };
        Draw::Paint { erase, fill: fill.clone(), bind, offset, picture }
    }
}

fn layer_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    entry: &str,
    target: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("layout paint"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(target)],
        }),
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[test]
fn centered_at_one_keeps_the_original_size() {
    let picture = Picture {
        position: 0,
        plays: crate::model::look::Plays::Always,
        source: crate::model::look::Source::new("photo.jpg".into(), 0.),
        fit: Fit::Center,
        anchor: [0.5; 2],
        scale: 1.,
        opacity: 1.,
    };
    assert_eq!(placement(&picture, [8192., 4096.], [1000., 600.]), [-3596., -1748., 8192., 4096.]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a graphics adapter"]
    fn alternating_windows_reuse_their_targets() {
        let mut gpu = Gpu::new(wgpu::Instance::default(), None).unwrap();
        let mut fonts = crate::ui::text::Fonts::bundled();
        let mut frames = Vec::new();
        for window in [1, 2, 1, 2] {
            let scene = crate::ui::scene::Scene {
                window_id: Some(crate::model::layout::WindowId(window)),
                painted: 1.,
                size: (window as f32 * 100., 100.),
                items: vec![Item::Snapshot([4., 0.])].into(),
                ..Default::default()
            };
            gpu.shot(&scene, &mut fonts, 1., None).finish().unwrap();
            frames.push(gpu.paint.blur[&wgpu::TextureFormat::Rgba8Unorm].frame().clone());
        }
        assert_ne!(frames[0], frames[1]);
        assert_eq!(frames[..2], frames[2..]);
        gpu.forget_window(Some(WindowId(1)));
        assert_eq!(gpu.layout_pipelines().1, 1);
        gpu.forget_window(Some(WindowId(2)));
        assert_eq!(gpu.layout_pipelines(), (0, 0));
    }
}
