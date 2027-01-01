//! Per-browser `wgpu::Texture` store (`Bgra8Unorm`) so embedded Browser panes
//! composite directly inside `Gpu::draw` beneath Yori overlays and inside `shot`.

use std::collections::HashMap;

/// Shared GPU handles needed to create or update a surface texture.
pub(super) struct SurfaceBindCtx<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub layout: &'a wgpu::BindGroupLayout,
    pub globals: &'a wgpu::Buffer,
    pub sampler: &'a wgpu::Sampler,
    pub smooth_sampler: &'a wgpu::Sampler,
}

struct SurfaceTex {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    width: u32,
    height: u32,
}

/// Active off-screen surface textures keyed by stable surface id.
#[derive(Default)]
pub(super) struct SurfaceStore {
    entries: HashMap<u64, SurfaceTex>,
}

/// Pixel payload for one surface upload.
pub(super) struct SurfaceFrame<'a> {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub bgra: &'a [u8],
}

impl SurfaceStore {
    /// Upload a `width × height` BGRA8888 frame for `id`, reallocating if dimensions changed.
    pub(super) fn upload(&mut self, ctx: &SurfaceBindCtx<'_>, frame: SurfaceFrame<'_>) {
        let SurfaceFrame { id, width, height, bgra } = frame;
        if width == 0 || height == 0 || bgra.len() < (width as usize) * (height as usize) * 4 {
            return;
        }
        let recreate = self.entries.get(&id).is_none_or(|e| e.width != width || e.height != height);
        if recreate {
            let texture = ctx.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("browser-surface"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Bgra8Unorm,
                usage: surface_usage(),
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("browser-surface"),
                layout: ctx.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: ctx.globals.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(ctx.sampler) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(ctx.smooth_sampler) },
                ],
            });
            self.entries.insert(id, SurfaceTex { texture, bind_group, width, height });
        }
        if let Some(entry) = self.entries.get(&id) {
            ctx.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &entry.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &bgra[..(width as usize) * (height as usize) * 4],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: Some(height) },
                wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            );
        }
    }

    /// Release the texture for a closed browser surface.
    pub(super) fn remove(&mut self, id: u64) {
        self.entries.remove(&id);
    }

    /// Look up the bind group for drawing `id` in the render pass.
    pub(super) fn bind_group(&self, id: u64) -> Option<&wgpu::BindGroup> {
        self.entries.get(&id).map(|e| &e.bind_group)
    }
}

fn surface_usage() -> wgpu::TextureUsages {
    use wgpu::TextureUsages as Usage;
    let upload = Usage::TEXTURE_BINDING | Usage::COPY_DST;
    if cfg!(any(windows, test, feature = "harness")) { upload | Usage::COPY_SRC } else { upload }
}

#[cfg(any(windows, test, feature = "harness"))]
impl super::Gpu {
    /// Move the last frame of each viewer and web page, including idle ones
    /// that won't send another frame until their contents change.
    pub(in crate::ui) fn remade(&mut self, old: &Self) -> Result<(), String> {
        let device = self.device.clone();
        for (&id, surface) in &old.surfaces.entries {
            let (width, height) = (surface.width, surface.height);
            let pixels =
                super::checked(&old.device, || old.read_pixels(&surface.texture, wgpu::Origin3d::ZERO, width, height))
                    .map_err(|_| format!("cannot read surface {id}"))?
                    .pixels()?;
            super::checked(&device, || self.upload_surface(id, width, height, &pixels))
                .map_err(|_| format!("cannot restore surface {id}"))?;
        }
        Ok(())
    }
}
