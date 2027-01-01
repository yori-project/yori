//! Only a frame with glass needs a sampleable copy of the window. Keep
//! half-size results: the box shader samples them back at full resolution.
use super::paint::View;
use crate::model::layout::{MAX_WINDOWS, WindowId};
use wgpu::{Device, TextureFormat, TextureView};

const STEPS: usize = 5;
const PRECISION: f32 = 256.;

pub(super) struct Blur {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    targets: Vec<Targets>,
}

struct Targets {
    generation: u64,
    window: Option<WindowId>,
    size: [u32; 2],
    frame: Target,
    pyramid: Vec<Target>,
    outputs: [Target; 2],
}

struct Target {
    view: TextureView,
    bind: wgpu::BindGroup,
}

impl Blur {
    pub fn new(device: &Device, view: &View, generation: u64) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("backdrop"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blur.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("backdrop"),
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
                targets: &[Some(view.format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            multisample: Default::default(),
            depth_stencil: None,
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let targets = Targets::new(device, view, &pipeline, &sampler, generation);
        Self { pipeline, sampler, targets: vec![targets] }
    }

    pub fn resize(&mut self, device: &Device, view: &View, generation: u64) -> Result<(), ()> {
        // The first set belongs to the current pass. One set per live window
        // keeps alternating redraws independent without caching resize history.
        if let Some(i) = self.targets.iter().position(|t| t.window == view.window && t.size == dimensions(view)) {
            self.targets.swap(0, i);
            return Ok(());
        }
        let targets = super::checked(device, || Targets::new(device, view, &self.pipeline, &self.sampler, generation))?;
        self.forget(view.window);
        self.targets.insert(0, targets);
        self.targets.truncate(MAX_WINDOWS);
        Ok(())
    }

    pub fn generation(&self) -> u64 {
        self.targets[0].generation
    }

    pub fn select(&mut self, generation: u64) -> bool {
        let Some(i) = self.targets.iter().position(|t| t.generation == generation) else { return false };
        self.targets.swap(0, i);
        true
    }

    pub fn forget(&mut self, window: Option<WindowId>) -> bool {
        self.targets.retain(|t| t.window != window);
        !self.targets.is_empty()
    }

    pub fn frame(&self) -> &TextureView {
        &self.targets[0].frame.view
    }
    pub fn output(&self, slot: usize) -> &TextureView {
        &self.targets[0].outputs[slot].view
    }

    pub fn snapshot(&self, encoder: &mut wgpu::CommandEncoder, radii: [f32; 2]) {
        for (slot, radius) in radii.into_iter().enumerate() {
            if radius <= 0. {
                continue;
            }
            let depth = ((radius / 2.).log2().ceil() as usize).clamp(1, STEPS);
            let step = (radius / (1 << depth) as f32 * PRECISION).round().max(1.) as u32;
            let levels = &self.targets[0].pyramid[..if depth == 1 { 0 } else { depth }];
            let mut from = &self.targets[0].frame;
            for level in levels {
                self.filter(encoder, from, &level.view, step);
                from = level;
            }
            // Reuse each finer level as soon as it has been read.
            for level in levels.iter().rev().skip(1).take(depth.saturating_sub(2)) {
                self.filter(encoder, from, &level.view, step);
                from = level;
            }
            self.filter(encoder, from, self.output(slot), step);
        }
    }

    pub fn copy(&self, encoder: &mut wgpu::CommandEncoder, dst: &TextureView) {
        self.filter(encoder, &self.targets[0].frame, dst, 0);
    }

    fn filter(&self, encoder: &mut wgpu::CommandEncoder, source: &Target, dst: &TextureView, step: u32) {
        let mut pass = super::pass::begin(encoder, dst, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &source.bind, &[]);
        pass.draw(0..3, step..step + 1);
    }
}

fn dimensions(view: &View) -> [u32; 2] {
    [view.viewport[0] as u32, view.viewport[1] as u32]
}

impl Targets {
    fn new(
        device: &Device,
        view: &View,
        pipeline: &wgpu::RenderPipeline,
        sampler: &wgpu::Sampler,
        generation: u64,
    ) -> Self {
        let size = dimensions(view);
        let layout = pipeline.get_bind_group_layout(0);
        let at = |level: u32| Target::new(device, view.format, size.map(|x| x.div_ceil(1 << level)), &layout, sampler);
        Self {
            generation,
            window: view.window,
            size,
            frame: at(0),
            pyramid: (1..=STEPS as u32).map(at).collect(),
            outputs: [at(1), at(1)],
        }
    }
}

impl Target {
    fn new(
        device: &Device,
        format: TextureFormat,
        [width, height]: [u32; 2],
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("backdrop"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("backdrop"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        Self { view, bind }
    }
}
