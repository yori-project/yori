//! Change the native visual without closing a model window. The old OS
//! window remains visible until the replacement presents its first frame.
use super::placement::Placement;
use super::{App, Surface, gpu, platform};
use crate::model::layouts::window::{Behind, WindowKind, WindowRequest};
use crate::ui::window_kind::{Grant, Reason};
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
    pub(in crate::ui) fn replace_surface(
        &mut self,
        events: &ActiveEventLoop,
        request: WindowRequest,
        grant: Grant,
    ) -> Result<Grant, Reason> {
        let surface = self.ui().surface.as_ref().ok_or(Reason::WindowFailed)?;
        let old = surface.window.clone();
        let placement = Placement::capture(surface);
        let normal = surface.normal;
        let mut attributes = replacement_attributes(self.window_attributes(events), grant.kind, normal.size)
            .with_title(self.ui().title.clone());
        if let Some(position) = normal.position {
            attributes = attributes.with_position(position);
        }
        if grant.kind.behind != Behind::Solid {
            attributes = platform::desktop::transparent(attributes);
        }
        let window = self.make_window(events, attributes).map_err(window_error)?;
        #[cfg(target_os = "linux")]
        platform::desktop::inactive(&window)?;
        window.set_ime_purpose(winit::window::ImePurpose::Terminal);
        let grant = grant.try_blur(request, &window);
        if surface.transparent() == (grant.kind.behind != Behind::Solid) {
            return Ok(grant);
        }
        let mut next = self.stage_window(events, window, grant.kind, &old)?;
        next.normal = normal;
        self.adopt_surface(next, old, placement);
        Ok(grant)
    }

    fn stage_window(
        &mut self,
        _events: &ActiveEventLoop,
        window: Arc<Window>,
        kind: WindowKind,
        _old: &Window,
    ) -> Result<Surface, Reason> {
        self.prepare();
        let scene = self.build_for(kind);
        #[cfg(any(windows, feature = "harness"))]
        let mut migration =
            self.needs_migration(kind.behind).then(|| self.stage_migration(_events, _old)).transpose()?;
        let gpu = self.gpu.as_mut();
        #[cfg(any(windows, feature = "harness"))]
        let (gpu, scene) = if let Some(candidate) = &mut migration {
            // Layout textures belong to the old device. Their decoded sources
            // are queued for upload once the candidate is installed.
            let mut scene = scene;
            scene.items.retain(|item| !matches!(item,crate::ui::scene::Item::Paint(p) if p.texture.is_some()));
            (Some(&mut candidate.gpu), scene)
        } else {
            (gpu, scene)
        };
        let gpu = gpu.ok_or(Reason::WindowFailed)?;
        let mut next = Surface::replacement(window, gpu, kind.behind)?;
        next.first_frame(gpu, &scene, &mut self.fonts)?;
        #[cfg(any(windows, feature = "harness"))]
        if let Some(candidate) = migration {
            self.install_migration(candidate);
        }
        Ok(next)
    }

    fn adopt_surface(&mut self, mut next: Surface, old: Arc<Window>, placement: Placement) {
        old.set_ime_allowed(false);
        self.replace_ime_producer(&next.window);
        self.winit_ids.remove(&old.id());
        self.winit_ids.insert(next.window.id(), self.ui_current);
        next.reveal(placement);
        let ui = self.ui_mut();
        ui.cursor = None;
        ui.occluded = false;
        ui.scale = next.window.scale_factor();
        ui.surface = Some(next);
        self.redraw_now();
    }
}

pub(super) fn window_error(why: String) -> Reason {
    eprintln!("yori-app: reopening window: {why}");
    Reason::WindowFailed
}

impl Surface {
    // Hidden windows may never receive a paint event. Present here, with
    // the working surface and its input route still installed.
    fn first_frame(
        &mut self,
        gpu: &mut gpu::Gpu,
        scene: &crate::ui::scene::Scene,
        fonts: &mut crate::ui::text::Fonts,
    ) -> Result<(), Reason> {
        use wgpu::CurrentSurfaceTexture::{Suboptimal, Success};
        gpu::checked(&gpu.device.clone(), || {
            #[cfg(feature = "harness")]
            if super::fault("acquire") {
                return Err(Reason::WindowFailed);
            }
            let texture = match self.surface.as_ref().ok_or(Reason::WindowFailed)?.get_current_texture() {
                Success(t) | Suboptimal(t) => t,
                _ => return Err(Reason::WindowFailed),
            };
            self.draw(gpu, scene, fonts, texture);
            #[cfg(feature = "harness")]
            if super::fault("present") {
                return Err(Reason::WindowFailed);
            }
            Ok(())
        })
        .map_err(|_| Reason::WindowFailed)?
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
