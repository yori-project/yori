//! A second pipeline only for the layers the glyph pipeline cannot draw.
//! Stops are uniform across a layer. The colour of each pixel is chosen
//! at device resolution, even at a hard edge.
use super::Gpu;
use crate::model::look::{Fit, MAX_STOPS, Paint, Picture, Shape};
use crate::ui::scene::Painted;
use std::collections::HashMap;
mod uniforms;
use uniforms::Uniforms;

pub(super) enum Draw {
    Surface(u64),
    Paint(wgpu::RenderPipeline, wgpu::BindGroup, u32),
}

pub(super) struct View {
    pub scale: f32,
    pub offset: (f32, f32),
    pub viewport: [f32; 4],
    pub format: wgpu::TextureFormat,
}

#[derive(Default)]
pub(super) struct Pipelines {
    formats: HashMap<wgpu::TextureFormat, Pipeline>,
    failed: bool,
}
struct Pipeline {
    pipeline: wgpu::RenderPipeline,
    uniforms: Uniforms,
    edge: wgpu::Sampler,
    tile: wgpu::Sampler,
}

impl Gpu {
    pub(in crate::ui) fn drop_paint(&mut self) {
        self.paint.formats.clear();
    }

    pub(in crate::ui) fn paint_failed(&self) -> bool {
        self.paint.failed
    }

    pub(super) fn begin_paint(&mut self, scene: &crate::ui::scene::Scene, view: &View) {
        self.paint.failed = false;
        if scene.painted == 0. {
            return;
        }
        let count = scene.items.iter().filter(|i| matches!(i, crate::ui::scene::Item::Paint(_))).count();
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
        let mut values = [[0.0; 4]; 5 + 2 * MAX_STOPS];
        let r = p.rect;
        values[0] = [
            (r.x - view.offset.0) * view.scale,
            (r.y - view.offset.1) * view.scale,
            r.w * view.scale,
            r.h * view.scale,
        ];
        values[1] = clip;
        values[2] = view.viewport;
        values[4][0] = p.radius * view.scale;
        let mut texture = &self.atlas.view;
        let mut sampler = &pipeline.edge;
        let picture = p.texture.as_ref().and_then(std::sync::Weak::upgrade);
        match (&*p.layer, &picture) {
            (Paint::Image(image), Some(t)) => {
                texture = &t.view;
                let tile = image.fit == Fit::Tile;
                if tile {
                    sampler = &pipeline.tile
                }
                values[3] = placement(image, t.original, [r.w, r.h]).map(|n| n * view.scale);
                values[4][1] = image.opacity;
                values[4][3] = if tile { 3.0 } else { 2.0 };
            }
            (Paint::Gradient(g), _) => gradient(g, &mut values),
            _ => return None,
        }
        let result = pipeline.uniforms.add(&self.device, texture, sampler, &values);
        match result {
            Ok((bind, offset)) => Some(Draw::Paint(pipeline.pipeline.clone(), bind, offset)),
            Err(()) => {
                self.paint.failed = true;
                None
            }
        }
    }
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
        values[5 + 2 * i] = [r * a, g * a, b * a, a];
        values[6 + 2 * i][0] = *at;
    }
}

fn placement(image: &Picture, [w, h]: [f32; 2], [width, height]: [f32; 2]) -> [f32; 4] {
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
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("layout paint"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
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
        Pipeline {
            pipeline,
            uniforms,
            edge: sampler(wgpu::AddressMode::ClampToEdge),
            tile: sampler(wgpu::AddressMode::Repeat),
        }
    }
}

#[test]
fn centered_at_one_keeps_the_original_size() {
    let picture = Picture { path: "photo.jpg".into(), fit: Fit::Center, anchor: [0.5; 2], scale: 1., opacity: 1. };
    assert_eq!(placement(&picture, [8192., 4096.], [1000., 600.]), [-3596., -1748., 8192., 4096.]);
}
