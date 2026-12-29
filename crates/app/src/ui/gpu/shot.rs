//! A shot: the window's drawing made in an offscreen texture and read back
//! as a PNG. Its own module as the one way out of the GPU.

use super::Gpu;
use crate::model::layout::Rect;
use crate::ui::scene::Scene;
use crate::ui::text::Fonts;

impl Gpu {
    /// Draw `scene` offscreen: the whole window, or the logical `region`
    /// of it (one pane). The drawing is submitted here; reading it back and
    /// making the PNG ([`Shot::finish`]) can happen on another thread.
    pub fn shot(&mut self, scene: &Scene, fonts: &mut Fonts, scale: f32, region: Option<Rect>) -> Shot {
        let window = Rect::new(0., 0., scene.size.0, scene.size.1);
        let area = region.unwrap_or(window);
        // A backdrop samples pixels outside the requested region.
        let target = if scene.snapshots() { window } else { area };
        let pixels = |n: f32| ((n * scale).round() as u32).max(1);
        let (width, height) = (pixels(target.w), pixels(target.h));
        let (w, h) = (pixels(area.w).min(width), pixels(area.h).min(height));
        let origin = wgpu::Origin3d {
            x: (((area.x - target.x) * scale).round() as u32).min(width - w),
            y: (((area.y - target.y) * scale).round() as u32).min(height - h),
            z: 0,
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shot"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.draw(scene, fonts, &view, format, (width, height), scale, (target.x, target.y));
        let row = (w * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shot"),
            size: u64::from(row) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("shot") });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([encoder.finish()]);
        Shot { device: self.device.clone(), buffer, row, w, h }
    }
}

/// A shot drawn and on its way back from the GPU.
pub struct Shot {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    row: u32,
    w: u32,
    h: u32,
}

impl Shot {
    /// Wait for the drawing, read it back and make the PNG: its bytes,
    /// width and height. Blocks; meant for a thread other than the window's.
    pub fn finish(self) -> Result<(Vec<u8>, u32, u32), String> {
        let Shot { device, buffer, row, w, h } = self;
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("drawing the shot: {e}"))?;
        rx.recv()
            .map_err(|_| "drawing the shot: no answer".to_string())?
            .map_err(|e| format!("reading the shot: {e}"))?;
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        {
            let data = slice.get_mapped_range().map_err(|e| format!("reading the shot: {e}"))?;
            for y in 0..h as usize {
                let start = y * row as usize;
                pixels.extend_from_slice(&data[start..start + (w * 4) as usize]);
            }
        }
        buffer.unmap();
        // The window is opaque: what's drawn is over its background.
        for px in pixels.chunks_mut(4) {
            px[3] = 255;
        }
        let mut png_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, w, h);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|e| format!("writing the shot: {e}"))?;
            writer.write_image_data(&pixels).map_err(|e| format!("writing the shot: {e}"))?;
        }
        Ok((png_bytes, w, h))
    }
}
