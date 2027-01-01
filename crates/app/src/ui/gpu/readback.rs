//! Copy a rectangle of a four-channel texture with aligned rows.
use super::Gpu;

pub(super) struct Readback {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    row: u32,
    width: u32,
    height: u32,
}

impl Gpu {
    pub(super) fn read_pixels(&self, texture: &wgpu::Texture, origin: wgpu::Origin3d, w: u32, h: u32) -> Readback {
        let row = (w * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(row) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("readback") });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([encoder.finish()]);
        Readback { device: self.device.clone(), buffer, row, width: w, height: h }
    }
}

impl Readback {
    pub(super) fn pixels(self) -> Result<Vec<u8>, String> {
        let Self { device, buffer, row, width: w, height: h } = self;
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("drawing pixels: {e}"))?;
        rx.recv().map_err(|_| "drawing pixels: no answer".to_string())?.map_err(|e| format!("reading pixels: {e}"))?;
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        {
            let data = slice.get_mapped_range().map_err(|e| format!("reading pixels: {e}"))?;
            for y in 0..h as usize {
                let start = y * row as usize;
                pixels.extend_from_slice(&data[start..start + (w * 4) as usize]);
            }
        }
        buffer.unmap();
        Ok(pixels)
    }
}
