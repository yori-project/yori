//! DXGI presentation is an instance option. Stage every surface and all
//! resident pixels before changing the device shared by the windows.
use super::{App, Surface, gpu::Gpu};
use crate::model::layouts::window::Behind;
use crate::ui::window_kind::Reason;
use std::collections::HashMap;
use std::sync::Arc;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

impl App {
    /// A restored see-through layout can go straight to DirectX, before
    /// there are any pictures or windows to migrate.
    pub(super) fn first_composition_surface(&mut self, events: &ActiveEventLoop) -> Result<Surface, Reason> {
        let attributes = super::platform::desktop::transparent(self.window_attributes(events)).with_visible(false);
        let window = self.make_window(events, attributes).map_err(super::replace::window_error)?;
        let surface = self.start_composition_device(events, window)?;
        surface.window.set_visible(true);
        Ok(surface)
    }

    pub(super) fn start_composition_device(
        &mut self,
        events: &ActiveEventLoop,
        window: Arc<Window>,
    ) -> Result<Surface, Reason> {
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(events.owned_display_handle()));
        descriptor.backends = wgpu::Backends::DX12;
        descriptor.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        let instance = wgpu::Instance::new(descriptor);
        let mut gpu = Gpu::new(instance.clone(), None).map_err(device_error)?;
        gpu.visual = true;
        let first = Surface::replacement(window, &gpu, Behind::SeeThrough)?;
        let mut others = HashMap::new();
        let current = self.ui().surface.as_ref().map(|s| s.window.id());
        for other in self.os_windows().filter(|w| Some(w.id()) != current) {
            others.insert(other.id(), Surface::replacement(other.clone(), &gpu, Behind::Solid)?);
        }
        if let Some(old) = &self.gpu {
            gpu.remade(old).map_err(device_error)?;
        }
        let ordinary = self.wins.values_mut().filter_map(|ui| ui.surface.as_mut());
        for surface in ordinary.chain(self.reviews.surfaces_mut()) {
            if let Some(next) = others.remove(&surface.window.id()) {
                *surface = next;
            }
        }
        self.instance = Some(instance);
        self.gpu = Some(gpu);
        self.assets.discard_textures();
        for ui in self.wins.values_mut() {
            ui.dressing.reload_pictures();
        }
        self.redraw_all();
        self.redraw_all_reviews();
        Ok(first)
    }
}

fn device_error(why: String) -> Reason {
    eprintln!("yori-app: switching to DirectX composition: {why}");
    Reason::DeviceFailed
}
