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
        Shot { readback: self.read_pixels(&texture, origin, w, h), w, h, transparent: scene.transparent() }
    }
}

/// A shot drawn and on its way back from the GPU.
pub struct Shot {
    readback: super::readback::Readback,
    transparent: bool,
    w: u32,
    h: u32,
}

impl Shot {
    /// Read the drawing and encode it on the shot thread.
    pub fn finish(self) -> Result<(Vec<u8>, u32, u32), String> {
        let Shot { readback, w, h, transparent } = self;
        let mut pixels = readback.pixels()?;
        // PNG stores straight colours. The compositor takes premultiplied ones.
        for px in pixels.chunks_mut(4) {
            let alpha = u16::from(px[3]);
            if !transparent {
                px[3] = 255;
            } else if (1..255).contains(&alpha) {
                for channel in &mut px[..3] {
                    *channel = ((u16::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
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
