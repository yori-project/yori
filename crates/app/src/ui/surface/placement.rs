//! Maximized and fullscreen dimensions must not become the restore bounds.
use super::{Surface, platform::desktop};
use std::sync::Arc;
use winit::dpi::{PhysicalPosition, PhysicalSize};
#[cfg(windows)]
use winit::platform::windows::WindowExtWindows;
use winit::window::{Fullscreen, Window};

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub size: PhysicalSize<u32>,
    pub position: Option<PhysicalPosition<i32>>,
}

impl Bounds {
    pub fn of(window: &Window) -> Self {
        Self { size: window.inner_size(), position: window.outer_position().ok() }
    }
}

#[derive(Clone)]
pub(super) struct Placement {
    focused: Option<Arc<Window>>,
    minimized: bool,
    maximized: bool,
    fullscreen: Option<Fullscreen>,
}

impl Placement {
    pub fn capture(surface: &Surface) -> Self {
        // A second reload may arrive before the first map notification.
        if let Some(pending) = &surface.mapping {
            return pending.clone();
        }
        let window = &surface.window;
        Self {
            focused: window.has_focus().then(|| window.clone()),
            minimized: window.is_minimized() == Some(true),
            maximized: window.is_maximized(),
            fullscreen: window.fullscreen(),
        }
    }

    pub fn fullscreen(&self) -> bool {
        self.fullscreen.is_some()
    }
}

impl Surface {
    pub(in crate::ui) fn fullscreen(&self) -> bool {
        self.mapping.as_ref().is_some_and(Placement::fullscreen) || self.window.fullscreen().is_some()
    }

    pub(in crate::ui) fn remember_bounds(&mut self) {
        if self.mapping.is_none()
            && !self.window.is_maximized()
            && self.window.fullscreen().is_none()
            && self.window.is_minimized() != Some(true)
        {
            self.normal = Bounds::of(&self.window);
        }
    }

    pub(super) fn reveal(&mut self, placement: Placement) {
        self.mapping = Some(placement);
        // SW_MAXIMIZE and fullscreen positioning can activate a window
        // independently of the initial non-activating show.
        #[cfg(windows)]
        self.window.set_enable(false);
        self.window.set_visible(true);
        self.mapped();
    }

    pub(in crate::ui) fn mapped(&mut self) {
        if self.mapping.is_none() || self.window.is_visible() == Some(false) {
            return;
        }
        let Some(placement) = self.mapping.take() else { return };
        if placement.maximized {
            self.window.set_maximized(true);
        }
        if placement.fullscreen.is_some() {
            self.window.set_fullscreen(placement.fullscreen);
        }
        if placement.minimized {
            self.window.set_minimized(true);
        }
        #[cfg(windows)]
        self.window.set_enable(true);
        if !placement.minimized
            && let Some(old) = placement.focused.filter(|w| w.has_focus())
        {
            desktop::restore_focus(&old, &self.window);
        }
    }
}
