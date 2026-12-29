//! A failed configure can retire the swap chain even when the requested
//! configuration was never installed. Only acquire from a configured surface.
use super::{App, Surface, gpu, replace::window_error};
use crate::model::layouts::window::Behind;
use crate::ui::window_kind::Reason;
use std::sync::Arc;
use winit::window::Window;

impl App {
    pub(in crate::ui) fn set_live_alpha(&mut self, behind: Behind) -> Result<(), Reason> {
        let gpu = self.gpu.as_ref().ok_or(Reason::WindowFailed)?;
        let ui = self.wins.get_mut(&self.ui_current).ok_or(Reason::WindowFailed)?;
        let surface = ui.surface.as_mut().ok_or(Reason::WindowFailed)?;
        let mode = surface.mode(behind)?;
        let mut config = surface.config.clone();
        config.alpha_mode = mode;
        #[cfg(feature = "harness")]
        if super::fault("configure") || super::fault("restore") {
            config.width = 0;
        }
        if surface.configure(gpu, &config).is_err() {
            let previous = surface.config.clone();
            #[cfg(feature = "harness")]
            let previous =
                if super::fault("restore") { wgpu::SurfaceConfiguration { height: 0, ..previous } } else { previous };
            surface.configure(gpu, &previous).or_else(|_| surface.recreate(gpu))?;
            return Err(Reason::WindowFailed);
        }
        surface.config = config;
        surface.window.set_transparent(behind != Behind::Solid);
        Ok(())
    }
}

impl Surface {
    pub(in crate::ui) fn transparent(&self) -> bool {
        self.config.alpha_mode != wgpu::CompositeAlphaMode::Auto
    }

    pub(super) fn replacement(window: Arc<Window>, gpu: &gpu::Gpu, behind: Behind) -> Result<Self, Reason> {
        let surface = gpu.instance.create_surface(window.clone()).map_err(|e| window_error(e.to_string()))?;
        let mut next = Self::prepare(window, surface, gpu).map_err(window_error)?;
        next.config.alpha_mode = next.mode(behind)?;
        next.configure(gpu, &next.config)?;
        Ok(next)
    }

    fn mode(&self, behind: Behind) -> Result<wgpu::CompositeAlphaMode, Reason> {
        match behind {
            Behind::Solid => Ok(wgpu::CompositeAlphaMode::Auto),
            _ => self.alpha.ok_or(Reason::NoAlpha),
        }
    }

    pub(super) fn configure(&self, gpu: &gpu::Gpu, config: &wgpu::SurfaceConfiguration) -> Result<(), Reason> {
        let surface = self.surface.as_ref().ok_or(Reason::WindowFailed)?;
        gpu::checked(&gpu.device, || surface.configure(&gpu.device, config)).map_err(|()| Reason::WindowFailed)
    }

    fn restore(&mut self, gpu: &gpu::Gpu) -> Result<(), Reason> {
        self.configure(gpu, &self.config).or_else(|_| self.recreate(gpu))
    }

    fn recreate(&mut self, gpu: &gpu::Gpu) -> Result<(), Reason> {
        let behind = if self.transparent() { Behind::SeeThrough } else { Behind::Solid };
        // Some backends allow only one swap chain per native window.
        // A failed recreation leaves no invalid chain for the next frame.
        self.surface = None;
        let fresh = Self::replacement(self.window.clone(), gpu, behind)?;
        self.surface = fresh.surface;
        self.config = fresh.config;
        self.alpha = fresh.alpha;
        Ok(())
    }

    pub(in crate::ui) fn resize(&mut self, gpu: &gpu::Gpu, size: winit::dpi::PhysicalSize<u32>) {
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        if self.restore(gpu).is_err() {
            eprintln!("yori-app: unable to resize the drawing surface");
        }
    }

    pub(in crate::ui) fn acquire(&mut self, gpu: &gpu::Gpu) -> Option<wgpu::SurfaceTexture> {
        if self.surface.is_none() && self.recreate(gpu).is_err() {
            eprintln!("yori-app: unable to recreate the drawing surface");
            return None;
        }
        let surface = self.surface.as_ref()?;
        let acquired = gpu::checked(&gpu.device, || surface.get_current_texture());
        self.acquired(gpu, acquired)
    }

    pub(super) fn acquired(
        &mut self,
        gpu: &gpu::Gpu,
        acquired: Result<wgpu::CurrentSurfaceTexture, ()>,
    ) -> Option<wgpu::SurfaceTexture> {
        use wgpu::CurrentSurfaceTexture::*;
        let result = match acquired {
            Ok(Success(t) | Suboptimal(t)) => return Some(t),
            Ok(Outdated) => self.restore(gpu),
            Ok(Lost | Validation) | Err(()) => self.recreate(gpu),
            _ => return None,
        };
        if result.is_ok() {
            self.window.request_redraw();
        } else {
            eprintln!("yori-app: unable to recover the drawing surface");
        }
        None
    }
}
