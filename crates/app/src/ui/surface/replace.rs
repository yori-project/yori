//! Change the native visual without closing a model window. The old OS
//! window remains visible until the replacement presents its first frame.
use super::{App, Surface, gpu, platform};
use crate::model::layouts::window::{Behind, WindowKind};
use crate::ui::window_kind::Reason;
use std::sync::Arc;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

fn replacement_attributes(
    attributes: winit::window::WindowAttributes,
    kind: WindowKind,
    size: winit::dpi::PhysicalSize<u32>,
) -> winit::window::WindowAttributes {
    attributes
        .with_active(false)
        .with_visible(false)
        .with_decorations(kind.bar == crate::model::layouts::window::Bar::Shown)
        .with_inner_size(size)
}

impl App {
    pub(in crate::ui) fn replace_surface(&mut self, events: &ActiveEventLoop, kind: WindowKind) -> Result<(), Reason> {
        let old = self.ui().surface.as_ref().ok_or(Reason::WindowFailed)?.window.clone();
        let mut attributes = replacement_attributes(self.window_attributes(events), kind, old.inner_size())
            .with_maximized(old.is_maximized())
            .with_fullscreen(old.fullscreen())
            .with_title(self.ui().title.clone());
        if let Ok(position) = old.outer_position() {
            attributes = attributes.with_position(position);
        }
        if kind.behind != Behind::Solid {
            attributes = platform::desktop::transparent(attributes);
        }
        let window = self.make_window(events, attributes).map_err(window_error)?;
        window.set_ime_purpose(winit::window::ImePurpose::Terminal);
        let next = self.replacement(events, window, kind.behind)?;
        self.adopt_surface(next, old);
        Ok(())
    }

    fn replacement(
        &mut self,
        _events: &ActiveEventLoop,
        window: Arc<Window>,
        behind: Behind,
    ) -> Result<Surface, Reason> {
        #[cfg(windows)]
        if behind != Behind::Solid && !self.gpu.as_ref().is_some_and(|gpu| gpu.visual) {
            return self.start_composition_device(_events, window);
        }
        let gpu = self.gpu.as_ref().ok_or(Reason::WindowFailed)?;
        Surface::replacement(window, gpu, behind)
    }

    fn adopt_surface(&mut self, mut next: Surface, old: Arc<Window>) {
        old.set_ime_allowed(false);
        self.replace_ime_producer(&next.window);
        self.winit_ids.remove(&old.id());
        self.winit_ids.insert(next.window.id(), self.ui_current);
        let ui = self.ui_mut();
        next.previous = ui.surface.as_mut().and_then(|s| s.previous.take()).or(Some(old));
        ui.cursor = None;
        ui.occluded = false;
        ui.scale = next.window.scale_factor();
        ui.surface = Some(next);
        self.redraw_now();
    }

    pub(in crate::ui) fn set_live_alpha(&mut self, behind: Behind) -> Result<(), Reason> {
        let gpu = self.gpu.as_ref().ok_or(Reason::WindowFailed)?;
        let ui = self.wins.get_mut(&self.ui_current).ok_or(Reason::WindowFailed)?;
        let surface = ui.surface.as_mut().ok_or(Reason::WindowFailed)?;
        surface.configure_alpha(gpu, behind)?;
        surface.window.set_transparent(behind != Behind::Solid);
        Ok(())
    }
}

pub(super) fn window_error(why: String) -> Reason {
    eprintln!("yori-app: reopening window: {why}");
    Reason::WindowFailed
}

impl Surface {
    pub(in crate::ui) fn transparent(&self) -> bool {
        self.config.alpha_mode != wgpu::CompositeAlphaMode::Auto
    }

    pub(super) fn replacement(window: Arc<Window>, gpu: &gpu::Gpu, behind: Behind) -> Result<Self, Reason> {
        let surface = gpu.instance.create_surface(window.clone()).map_err(|e| window_error(e.to_string()))?;
        let mut next = Self::prepare(window, surface, gpu).map_err(window_error)?;
        next.configure_alpha(gpu, behind)?;
        Ok(next)
    }

    fn configure_alpha(&mut self, gpu: &gpu::Gpu, behind: Behind) -> Result<(), Reason> {
        let mut config = self.config.clone();
        config.alpha_mode = match behind {
            Behind::Solid => wgpu::CompositeAlphaMode::Auto,
            _ => self.alpha.ok_or(Reason::NoAlpha)?,
        };
        gpu::checked(&gpu.device, || self.surface.configure(&gpu.device, &config)).map_err(|_| Reason::WindowFailed)?;
        self.config = config;
        Ok(())
    }

    pub(super) fn reveal(&mut self) {
        let Some(old) = self.previous.take() else { return };
        let focused = old.has_focus();
        self.window.set_visible(true);
        if old.is_minimized() == Some(true) {
            self.window.set_minimized(true);
        } else if focused {
            platform::desktop::restore_focus(&old, &self.window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::layouts::window::Bar;

    #[test]
    fn a_replacement_never_auto_activates() {
        let attrs = replacement_attributes(
            Window::default_attributes().with_active(true),
            WindowKind::default(),
            (800, 600).into(),
        );
        assert!(!attrs.active && !attrs.visible);
    }

    #[test]
    fn frameless_changes_size_the_client_without_a_frame() {
        let size = winit::dpi::PhysicalSize::new(800, 600);
        for behind in [Behind::Solid, Behind::SeeThrough, Behind::Solid] {
            let attrs =
                replacement_attributes(Window::default_attributes(), WindowKind { bar: Bar::Hidden, behind }, size);
            assert!(!attrs.decorations);
            assert_eq!(attrs.inner_size, Some(size.into()));
        }
    }
}
