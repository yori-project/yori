//! A window owns its paint uniforms while its command list can be replayed.
use super::{Draw, Pipelines, Uniforms};
use crate::ui::gpu::Frame;

impl Pipelines {
    pub(in crate::ui::gpu) fn recycle(&mut self, format: wgpu::TextureFormat, buffer: wgpu::Buffer) {
        if let Some(pipeline) = self.formats.get_mut(&format) {
            pipeline.uniforms.recycle(buffer);
        }
    }

    pub(in crate::ui::gpu) fn detach(&mut self, format: wgpu::TextureFormat) -> Option<wgpu::Buffer> {
        self.formats.get_mut(&format)?.uniforms.detach()
    }

    pub(in crate::ui::gpu) fn change_picture(
        &self,
        device: &wgpu::Device,
        frame: &mut Frame,
        player: &crate::ui::look_assets::animation::Player,
    ) -> Result<(), ()> {
        let Some(buffer) = &frame.uniforms else { return Ok(()) };
        let pipeline = self.formats.get(&frame.view.format).ok_or(())?;
        let sampler = if player.tile { &pipeline.tile } else { &pipeline.edge };
        let mut binding = None;
        for (_, draw) in &mut frame.draws {
            let Draw::Paint { picture: Some(position), bind, .. } = draw else { continue };
            if *position != player.position {
                continue;
            }
            if binding.is_none() {
                binding = Some(Uniforms::bind(device, &pipeline.uniforms.layout, buffer, player.view(), sampler)?);
            }
            bind.clone_from(binding.as_ref().ok_or(())?);
        }
        Ok(())
    }
}
