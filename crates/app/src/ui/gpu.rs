//! Drawing a [`Scene`] with wgpu (D21): one instanced pipeline for rounded
//! rectangles with borders, lines, and glyphs and SVG program marks from our
//! own atlas. The same code draws the window and `shot`'s offscreen texture, so
//! a shot is exactly what the window shows, on every platform and with no
//! screen at all.

mod atlas;
mod checked;
pub(super) use checked::checked;
mod blur;
mod instances;
pub(super) mod paint;
mod pass;
use pass::{PassDraw, PassTarget};
mod readback;
mod replay;
pub(super) use replay::Frame;
mod shader;
mod shot;
mod surfaces;

use super::scene::Scene;
use super::text::Fonts;
use atlas::{ATLAS, Atlas, Packer, build_frame};
use shader::SHADER;
pub use shot::Shot;
use std::collections::HashMap;
use std::time::Instant;
use surfaces::{SurfaceBindCtx, SurfaceFrame, SurfaceStore};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    rect: [f32; 4],
    fill: [f32; 4],
    border: [f32; 4],
    extra: [f32; 4],
    params: [f32; 4],
    /// Device pixels outside `[x0, y0, x1, y1)` aren't drawn: a terminal's
    /// glyphs stay inside its area (a wide glyph in the last column shown,
    /// an italic or emoji overhang).
    clip: [f32; 4],
}

/// No clipping.
const NO_CLIP: [f32; 4] = [-1e9, -1e9, 1e9, 1e9];

/// The device and everything drawing needs.
pub struct Gpu {
    #[cfg(windows)]
    pub(super) visual: bool,
    /// The wgpu instance.
    pub instance: wgpu::Instance,
    /// The adapter in use.
    pub adapter: wgpu::Adapter,
    /// The device.
    pub device: wgpu::Device,
    /// Its queue.
    pub queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    /// For a mark drawn larger than it was rasterised.
    smooth_sampler: wgpu::Sampler,
    globals: wgpu::Buffer,
    atlas: Atlas,
    instances: Option<(wgpu::Buffer, usize)>,
    /// A number for each SVG mark drawn so far, by its file's name, for
    /// its atlas keys (a few: one per catalog entry at most).
    mark_ids: HashMap<String, u32>,
    /// Per-browser BGRA8888 surface textures composited into the main render pass.
    surfaces: SurfaceStore,
    paint: paint::Pipelines,
}

impl Gpu {
    /// Open the device, able to draw on `surface` when there is one.
    pub fn new(instance: wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Gpu, String> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: surface,
            ..Default::default()
        }))
        .map_err(|e| format!("no graphics adapter: {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("yori"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| format!("no graphics device: {e}"))?;
        Self::allocate(instance, adapter, device, queue, size_of::<[f32; 4]>() as u64)
    }

    fn allocate(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
        globals_size: u64,
    ) -> Result<Self, String> {
        checked(&device.clone(), || {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("yori"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
            let layout = Self::binding_layout(&device);
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("yori"),
                bind_group_layouts: &[Some(&layout)],
                ..Default::default()
            });
            let sampler = Self::sampler(&device, wgpu::FilterMode::Nearest);
            let smooth_sampler = Self::sampler(&device, wgpu::FilterMode::Linear);
            let globals = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("globals"),
                size: globals_size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let atlas = Self::glyph_atlas(&device);
            Gpu {
                #[cfg(windows)]
                visual: false,
                instance,
                adapter,
                device,
                queue,
                layout,
                pipeline_layout,
                shader,
                pipelines: HashMap::new(),
                sampler,
                smooth_sampler,
                globals,
                atlas,
                instances: None,
                mark_ids: HashMap::new(),
                surfaces: SurfaceStore::default(),
                paint: Default::default(),
            }
        })
        .map_err(|()| "cannot allocate drawing resources".to_owned())
    }

    fn sampler(device: &wgpu::Device, filter: wgpu::FilterMode) -> wgpu::Sampler {
        device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: filter, min_filter: filter, ..Default::default() })
    }

    fn binding_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("yori"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        })
    }

    fn glyph_atlas(device: &wgpu::Device) -> Atlas {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glyphs"),
            size: wgpu::Extent3d { width: ATLAS, height: ATLAS, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Atlas { texture, view, packer: Packer::new(ATLAS) }
    }

    /// Upload a `width × height` BGRA8888 frame for surface `id`.
    pub fn upload_surface(&mut self, id: u64, width: u32, height: u32, bgra: &[u8]) {
        let ctx = SurfaceBindCtx {
            device: &self.device,
            queue: &self.queue,
            layout: &self.layout,
            globals: &self.globals,
            sampler: &self.sampler,
            smooth_sampler: &self.smooth_sampler,
        };
        self.surfaces.upload(&ctx, SurfaceFrame { id, width, height, bgra });
    }

    /// Drop the texture held for surface `id`.
    pub fn remove_surface(&mut self, id: u64) {
        self.surfaces.remove(id);
    }

    /// The adapter's name, for the log and `state`.
    pub fn adapter_name(&self) -> String {
        self.adapter.get_info().name
    }

    /// Glyphs in the atlas, how often it has filled and started again, and
    /// glyphs a frame had no room for.
    pub fn atlas_stats(&self) -> (u64, u64, u64) {
        let p = &self.atlas.packer;
        (p.glyphs.len() as u64, p.cleared, p.dropped)
    }

    fn pipeline(&mut self, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        let (device, layout, shader) = (&self.device, &self.pipeline_layout, &self.shader);
        self.pipelines.entry(format).or_insert_with(|| {
            let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("yori"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Instance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &attributes,
                    })],
                },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        })
    }

    /// Draw `scene` into `target` (of `format`, `size` device pixels).
    #[allow(clippy::too_many_arguments)] // a frame: what, where to, at what scale and offset
    pub fn draw(
        &mut self,
        scene: &Scene,
        fonts: &mut Fonts,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        scale: f32,
        offset: (f32, f32),
    ) {
        let viewport = [size.0 as f32, size.1 as f32, 0.0, 0.0];
        let view = paint::View { window: scene.window_id, scale, offset, viewport, format };
        let frame = self.compile(scene, fonts, view);
        self.submit(&frame, target);
    }

    fn compile(&mut self, scene: &Scene, fonts: &mut Fonts, view: paint::View) -> Frame {
        let (instances, draws) =
            build_frame(self, |g| &mut g.atlas.packer, Instant::now(), |g| g.instances(scene, fonts, &view));
        let blur = self.paint.backdrop(view.format, &draws).map(blur::Blur::generation);
        Frame { view, instances, draws, blur, clear: scene.clear, uniforms: None, atlas: self.atlas.packer.cleared }
    }

    fn submit(&mut self, frame: &Frame, target: &wgpu::TextureView) {
        let Frame { instances, draws, clear, .. } = frame;
        let paint::View { viewport, format, .. } = frame.view;
        self.queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&viewport));
        let bytes = std::mem::size_of_val(instances.as_slice()).max(std::mem::size_of::<Instance>());
        let needs = self.instances.as_ref().is_none_or(|(_, cap)| *cap < bytes);
        if needs {
            let cap = bytes.next_power_of_two();
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instances"),
                size: cap as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instances = Some((buffer, cap));
        }
        let Some((buffer, _)) = &self.instances else { return };
        if !instances.is_empty() {
            self.queue.write_buffer(buffer, 0, bytemuck::cast_slice(instances));
        }
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("yori"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.atlas.view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.smooth_sampler) },
            ],
        });
        let buffer = buffer.clone();
        let pipeline = self.pipeline(format).clone();
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        self.encode_pass(
            &mut encoder,
            PassTarget { target, clear: *clear, blur: self.paint.backdrop(format, draws) },
            PassDraw { pipeline: &pipeline, bind: &bind, buffer: &buffer, total: instances.len() as u32, draws },
        );
        self.queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests;
