//! Only the render thread owns these resources. One call advances at most
//! one frame's allowance, including rows from smaller mip levels.
use super::{Failure, Stamp, mipmaps::Mipmaps};
use crate::ui::gpu::{Gpu, checked};
use crate::ui::readable::SIDE;

pub(in crate::ui) const PER_FRAME: u32 = 4 << 20;

#[derive(Debug, PartialEq)]
pub(in crate::ui) struct Texture {
    pub view: wgpu::TextureView,
    pub sample: std::sync::Arc<image::RgbaImage>,
    pub(in crate::ui) delay: Option<std::time::Duration>,
    pub original: [f32; 2],
    pub(super) stamp: Stamp,
    pub(super) bytes: std::sync::Arc<u64>,
    pub(super) side: u32,
}

pub(super) struct Upload {
    pub bytes: std::sync::Arc<u64>,
    texture: wgpu::Texture,
    level: usize,
    row: u32,
}

impl Upload {
    pub fn start(gpu: &Gpu, pixels: &Mipmaps) -> Result<Self, Failure> {
        let (width, height) = pixels.levels[0].dimensions();
        let texture = checked(&gpu.device, || {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("layout picture"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: pixels.levels.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        })
        .map_err(|()| Failure::Gpu)?;
        Ok(Self { bytes: std::sync::Arc::new(pixels.bytes()), texture, level: 0, row: 0 })
    }

    pub fn advance(&mut self, gpu: &Gpu, pixels: &Mipmaps) -> Result<Option<Texture>, Failure> {
        let mut budget = PER_FRAME;
        self.band(gpu, pixels, &mut budget, None)
    }

    pub fn band(
        &mut self,
        gpu: &Gpu,
        pixels: &Mipmaps,
        budget: &mut u32,
        first: Option<&Texture>,
    ) -> Result<Option<Texture>, Failure> {
        checked(&gpu.device, || {
            while let Some(bytes) = self.write_rows(&gpu.queue, pixels, *budget) {
                *budget -= bytes;
            }
            gpu.queue.submit([]);
            (self.level == pixels.levels.len()).then(|| Texture {
                view: self.texture.create_view(&Default::default()),
                sample: first.map_or_else(
                    || {
                        let level = pixels
                            .levels
                            .iter()
                            .rev()
                            .find(|level| level.width().max(level.height()) >= SIDE)
                            .unwrap_or(&pixels.levels[0]);
                        std::sync::Arc::new(image::imageops::thumbnail(level, SIDE, SIDE))
                    },
                    |t| t.sample.clone(),
                ),
                delay: pixels.delay,
                stamp: pixels.stamp.clone(),
                original: pixels.original,
                bytes: self.bytes.clone(),
                side: pixels.side,
            })
        })
        .map_err(|()| Failure::Gpu)
    }

    fn write_rows(&mut self, queue: &wgpu::Queue, pixels: &Mipmaps, left: u32) -> Option<u32> {
        let image = pixels.levels.get(self.level)?;
        let (width, height) = image.dimensions();
        let stride = width * 4;
        let rows = (left / stride).min(height - self.row);
        if rows == 0 {
            return None;
        }
        let end = self.row + rows;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: self.level as u32,
                origin: wgpu::Origin3d { x: 0, y: self.row, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &image.as_raw()[(self.row * stride) as usize..(end * stride) as usize],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
            wgpu::Extent3d { width, height: rows, depth_or_array_layers: 1 },
        );
        self.row = end;
        if end == height {
            self.level += 1;
            self.row = 0;
        }
        Some(rows * stride)
    }
}
