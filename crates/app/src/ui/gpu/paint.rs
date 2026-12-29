//! A second pipeline only for the layers the glyph pipeline cannot draw.
//! Stops are uniform across a layer. The colour of each pixel is chosen
//! at device resolution, even at a hard edge.
use super::Gpu;
use crate::model::look::{Fit, MAX_STOPS, Paint, Picture, Shape};
use crate::ui::scene::Painted;
use std::collections::HashMap;
use wgpu::util::DeviceExt;

pub(super) enum Draw {
    Surface(u64),
    Paint(wgpu::RenderPipeline, wgpu::BindGroup),
}

pub(super) struct View {
    pub scale: f32,
    pub offset: (f32, f32),
    pub viewport: [f32; 4],
    pub format: wgpu::TextureFormat,
}

#[derive(Default)]
pub(super) struct Pipelines(HashMap<wgpu::TextureFormat, Pipeline>);
struct Pipeline {
    pipeline: wgpu::RenderPipeline,
    edge: wgpu::Sampler,
    tile: wgpu::Sampler,
}

impl Gpu {
    pub(in crate::ui) fn drop_paint(&mut self) {
        self.paint.0.clear();
    }

    pub(super) fn paint(&mut self, p: &Painted, view: &View, clip: [f32; 4]) -> Draw {
        let pipeline = self.paint.0.entry(view.format).or_insert_with(|| Pipeline::new(&self.device, view.format));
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
            _ => unreachable!("only ready pictures and gradients use this pipeline"),
        }
        let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("paint"),
            contents: bytemuck::cast_slice(&values),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("paint"),
            layout: &pipeline.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(texture) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        Draw::Paint(pipeline.pipeline.clone(), bind)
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
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("layout paint"),
            layout: None,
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
        Pipeline { pipeline, edge: sampler(wgpu::AddressMode::ClampToEdge), tile: sampler(wgpu::AddressMode::Repeat) }
    }
}

#[test]
fn centered_at_one_keeps_the_original_size() {
    let picture = Picture { path: "photo.jpg".into(), fit: Fit::Center, anchor: [0.5; 2], scale: 1., opacity: 1. };
    assert_eq!(placement(&picture, [8192., 4096.], [1000., 600.]), [-3596., -1748., 8192., 4096.]);
}
