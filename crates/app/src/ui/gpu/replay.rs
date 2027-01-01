//! The atlas and vertex buffer are shared across windows. Keep instance
//! lists per window and reselect its backdrop before encoding another pass.
use super::{Fonts, Gpu, Instance, Scene, paint};
use crate::model::theme::Rgba;
use crate::ui::look_assets::animation::Player;

pub(in crate::ui) struct Frame {
    pub(super) view: paint::View,
    pub(super) clear: Rgba,
    pub(super) instances: Vec<Instance>,
    pub(super) draws: Vec<(u32, paint::Draw)>,
    pub(super) atlas: u64,
    pub(super) blur: Option<u64>,
    pub(super) uniforms: Option<wgpu::Buffer>,
}

impl Gpu {
    pub(in crate::ui) fn recycle_frame(&mut self, frame: Frame) {
        if let Some(buffer) = frame.uniforms {
            self.paint.recycle(frame.view.format, buffer);
        }
    }

    pub(in crate::ui) fn moving_frame(
        &mut self,
        scene: &Scene,
        fonts: &mut Fonts,
        target: &wgpu::TextureView,
        players: &[Player],
    ) -> Frame {
        let texture = target.texture();
        let view = paint::View {
            window: scene.window_id,
            scale: scene.device_scale,
            offset: (0., 0.),
            viewport: [texture.width() as f32, texture.height() as f32, 0., 0.],
            format: texture.format(),
        };
        let mut frame = self.compile(scene, fonts, view);
        frame.uniforms = self.paint.detach(frame.view.format);
        for player in players {
            if self.change_picture(&mut frame, player).is_err() {
                self.paint.failed = true;
            }
        }
        self.submit(&frame, target);
        frame
    }

    pub(in crate::ui) fn change_picture(&self, frame: &mut Frame, player: &Player) -> Result<(), ()> {
        self.paint.change_picture(&self.device, frame, player)
    }

    pub(in crate::ui) fn replay(&mut self, frame: &Frame, target: &wgpu::TextureView) -> bool {
        let texture = target.texture();
        if self.atlas.packer.cleared != frame.atlas
            || frame.view.format != texture.format()
            || frame.view.viewport[..2] != [texture.width() as f32, texture.height() as f32]
        {
            return false;
        }
        // A fresh blur target cannot satisfy a bind group referencing the old output.
        if let Some(generation) = frame.blur
            && !self.paint.select_blur(&frame.view, generation)
        {
            return false;
        }
        self.submit(frame, target);
        true
    }
}
