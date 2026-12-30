//! Split the frame only at a backdrop snapshot.
use super::{Gpu, blur::Blur, paint};
pub(super) fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("frame"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}

impl Gpu {
    pub(super) fn encode_pass(&self, encoder: &mut wgpu::CommandEncoder, dst: PassTarget<'_>, draw: PassDraw<'_>) {
        let [r, g, b, a] = dst.clear.to_f32().map(f64::from);
        let target = dst.blur.map_or(dst.target, Blur::frame);
        let mut pass = begin(encoder, target, wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }));
        if draw.total == 0 && draw.draws.is_empty() {
            return;
        }
        pass.set_pipeline(draw.pipeline);
        pass.set_vertex_buffer(0, draw.buffer.slice(..));
        let mut cursor = 0u32;
        for (index, step) in draw.draws {
            let idx = *index;
            draw.instances(&mut pass, cursor..idx);
            cursor = idx;
            match step {
                paint::Draw::Snapshot(radii) => {
                    drop(pass);
                    dst.blur.expect("snapshot has a backdrop").snapshot(encoder, *radii);
                    pass = begin(encoder, target, wgpu::LoadOp::Load);
                    pass.set_pipeline(draw.pipeline);
                    pass.set_vertex_buffer(0, draw.buffer.slice(..));
                }
                paint::Draw::Surface(id) => {
                    if let Some(bind) = self.surfaces.bind_group(*id) {
                        pass.set_bind_group(0, bind, &[]);
                        pass.draw(0..4, idx..idx + 1);
                    }
                    cursor += 1;
                }
                paint::Draw::Paint { erase, fill, bind, offset, .. } => {
                    pass.set_bind_group(0, bind, &[*offset]);
                    // Replace a fraction of all four channels. Coverage and the
                    // blurred alpha are independent, so use two blend operations.
                    if let Some(mask) = erase {
                        pass.set_pipeline(mask);
                        pass.draw(0..4, 0..1);
                    }
                    pass.set_pipeline(fill);
                    pass.draw(0..4, 0..1);
                    pass.set_pipeline(draw.pipeline);
                }
            }
        }
        draw.instances(&mut pass, cursor..draw.total);
        drop(pass);
        if let Some(blur) = dst.blur {
            blur.copy(encoder, dst.target);
        }
    }
}

pub(super) struct PassTarget<'a> {
    pub blur: Option<&'a Blur>,
    pub target: &'a wgpu::TextureView,
    pub clear: crate::model::theme::Rgba,
}

pub(super) struct PassDraw<'a> {
    pub pipeline: &'a wgpu::RenderPipeline,
    pub bind: &'a wgpu::BindGroup,
    pub buffer: &'a wgpu::Buffer,
    pub total: u32,
    pub draws: &'a [(u32, paint::Draw)],
}

impl PassDraw<'_> {
    fn instances(&self, pass: &mut wgpu::RenderPass<'_>, range: std::ops::Range<u32>) {
        if !range.is_empty() {
            pass.set_bind_group(0, self.bind, &[]);
            pass.draw(0..4, range);
        }
    }
}
