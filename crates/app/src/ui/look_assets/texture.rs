//! Make mip levels off the UI thread. A small write per submission
//! bounds staging memory even for a square 4096-pixel photograph.
use super::{Failure, Stamp, decode::Pixels};
use image::RgbaImage;

const BAND: u32 = 4 << 20;
const LONGEST: u32 = 4096;

#[derive(Debug, PartialEq)]
pub(in crate::ui) struct Texture {
    pub view: wgpu::TextureView,
    pub original: [f32; 2],
    pub(super) stamp: Stamp,
    pub(super) bytes: u64,
}

#[derive(Clone)]
pub(super) struct Upload {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub available: u64,
}

impl Upload {
    pub fn load(&self, stamp: Stamp, bytes: &[u8]) -> Result<Texture, Failure> {
        let side = LONGEST.min(self.device.limits().max_texture_dimension_2d);
        let Pixels { original, mut pixels } = super::decode::decode(bytes, side)?;
        while size(&pixels) > self.available {
            if pixels.dimensions() == (1, 1) {
                return Err(Failure::Large);
            }
            pixels = half(&pixels);
        }
        let bytes = size(&pixels);
        let memory = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let view = self.upload(pixels);
        let failed = pollster::block_on(validation.pop()).is_some();
        let full = pollster::block_on(memory.pop()).is_some();
        if failed || full {
            return Err(Failure::Gpu);
        }
        Ok(Texture { view, original, stamp, bytes })
    }

    fn upload(&self, mut pixels: RgbaImage) -> wgpu::TextureView {
        let (width, height) = pixels.dimensions();
        let levels = width.max(height).ilog2() + 1;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("layout picture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for level in 0..levels {
            if level != 0 {
                pixels = half(&pixels)
            }
            self.write_level(&texture, level, &pixels);
        }
        texture.create_view(&Default::default())
    }

    fn write_level(&self, texture: &wgpu::Texture, level: u32, image: &RgbaImage) {
        let (width, height) = image.dimensions();
        let stride = width * 4;
        let rows = BAND / stride;
        for y in (0..height).step_by(rows as usize) {
            let end = (y + rows).min(height);
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: level,
                    origin: wgpu::Origin3d { x: 0, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &image.as_raw()[(y * stride) as usize..(end * stride) as usize],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
                wgpu::Extent3d { width, height: end - y, depth_or_array_layers: 1 },
            );
            self.queue.submit([]);
        }
    }
}

fn half(pixels: &RgbaImage) -> RgbaImage {
    image::imageops::thumbnail(pixels, (pixels.width() / 2).max(1), (pixels.height() / 2).max(1))
}

fn size(pixels: &RgbaImage) -> u64 {
    let (w, h) = pixels.dimensions();
    (0..=w.max(h).ilog2()).map(|i| 4 * u64::from((w >> i).max(1)) * u64::from((h >> i).max(1))).sum()
}
