//! A DXGI composition device is shared. Nothing drawn on the working
//! device is retired while the candidate can still fail.
use super::{App, Surface, gpu::Gpu};
use crate::model::layouts::window::Behind;
use crate::ui::window_kind::Reason;
use std::collections::HashMap;
use std::sync::Arc;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

pub(super) struct Migration {
    pub gpu: Gpu,
    others: HashMap<WindowId, Surface>,
}

impl App {
    #[cfg(windows)]
    pub(super) fn first_composition_surface(&mut self, events: &ActiveEventLoop) -> Result<Surface, Reason> {
        let request = self.workspace.win().layout.shown.as_ref().map(|l| l.window).unwrap_or_default();
        let attributes = super::platform::desktop::transparent(self.window_attributes(events))
            .with_decorations(request.kind.bar == crate::model::layouts::window::Bar::Shown)
            .with_visible(false);
        let window = self.make_window(events, attributes).map_err(super::replace::window_error)?;
        let gpu = composition_device(events)?;
        let surface = Surface::replacement(window, &gpu, Behind::SeeThrough)?;
        self.instance = Some(gpu.instance.clone());
        self.gpu = Some(gpu);
        surface.window.set_visible(true);
        Ok(surface)
    }

    pub(super) fn needs_migration(&self, behind: Behind) -> bool {
        if behind == Behind::Solid {
            return false;
        }
        #[cfg(windows)]
        return !self.gpu.as_ref().is_some_and(|gpu| gpu.visual);
        #[cfg(not(windows))]
        std::env::var_os("YORI_TEST_MIGRATE").is_some()
    }

    pub(super) fn stage_migration(&self, events: &ActiveEventLoop, old: &Window) -> Result<Migration, Reason> {
        #[cfg(feature = "harness")]
        if super::fault("device") {
            return Err(Reason::DeviceFailed);
        }
        let mut gpu = composition_device(events)?;
        let mut others = HashMap::new();
        for other in self.os_windows().filter(|window| window.id() != old.id()) {
            let next = Surface::replacement(Arc::clone(other), &gpu, Behind::Solid)?;
            #[cfg(feature = "harness")]
            if super::fault("secondary") {
                return Err(Reason::WindowFailed);
            }
            others.insert(other.id(), next);
        }
        if let Some(old) = &self.gpu {
            gpu.remade(old).map_err(device_error)?;
            #[cfg(feature = "harness")]
            if super::fault("resident") {
                return Err(Reason::DeviceFailed);
            }
        }
        Ok(Migration { gpu, others })
    }

    pub(super) fn install_migration(&mut self, mut migration: Migration) {
        let ordinary = self.wins.values_mut().filter_map(|ui| ui.surface.as_mut());
        for surface in ordinary.chain(self.reviews.surfaces_mut()) {
            if let Some(mut next) = migration.others.remove(&surface.window.id()) {
                next.normal = surface.normal;
                next.maximizing_from = surface.maximizing_from;
                next.mapping = surface.mapping.take();
                *surface = next;
            }
        }
        self.instance = Some(migration.gpu.instance.clone());
        self.gpu = Some(migration.gpu);
        self.assets.discard_textures();
        for ui in self.wins.values_mut() {
            ui.dressing.reload_pictures();
        }
        self.redraw_all();
    }
}

fn composition_device(events: &ActiveEventLoop) -> Result<Gpu, Reason> {
    let descriptor =
        wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(events.owned_display_handle()));
    #[cfg(windows)]
    let descriptor = {
        let mut descriptor = descriptor;
        descriptor.backends = wgpu::Backends::DX12;
        descriptor.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        descriptor
    };
    let instance = wgpu::Instance::new(descriptor);
    let gpu = Gpu::new(instance, None).map_err(device_error)?;
    #[cfg(windows)]
    let gpu = {
        let mut gpu = gpu;
        gpu.visual = true;
        gpu
    };
    Ok(gpu)
}

fn device_error(why: String) -> Reason {
    eprintln!("yori-app: switching to composition: {why}");
    Reason::DeviceFailed
}
