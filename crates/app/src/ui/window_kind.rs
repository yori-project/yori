//! One answer for the native window, its frame and automation.
use super::{
    App,
    platform::{self, desktop},
};
use crate::language::{Said, messages::layouts as says};
use crate::model::layout::WindowId;
use crate::model::layouts::window::{Bar, Behind, IfNoBlur, WindowKind, WindowRequest};
use serde::Serialize;
use winit::event_loop::ActiveEventLoop;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Reason {
    NoCompositor,
    NoAlpha,
    NoBlur,
    WindowFailed,
    #[cfg(any(windows, feature = "harness"))]
    DeviceFailed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Grant {
    pub kind: WindowKind,
    pub reason: Option<Reason>,
}

#[derive(Default)]
pub(super) struct Native {
    pub requested: WindowRequest,
    pub granted: Grant,
    pub recheck: bool,
}

impl Behind {
    fn possible(platform: Self, surface: bool) -> Result<Self, Reason> {
        match (platform, surface) {
            (Self::Solid, _) => Err(Reason::NoCompositor),
            (_, false) => Err(Reason::NoAlpha),
            _ => Ok(platform),
        }
    }
}

impl WindowRequest {
    #[cfg(windows)]
    pub(super) fn needs_composition(self) -> bool {
        self.kind.behind != Behind::Solid
            && self.resolve(Behind::possible(desktop::windows_support(), true)).kind.behind != Behind::Solid
    }

    fn resolve(self, available: Result<Behind, Reason>) -> Grant {
        use Behind::*;
        let (behind, reason) = match (self.kind.behind, available) {
            (Solid, _) => (Solid, None),
            (_, Err(why)) => (Solid, Some(why)),
            (Blur, Ok(SeeThrough)) => {
                let fallback = match self.fallback {
                    IfNoBlur::SeeThrough => SeeThrough,
                    IfNoBlur::Solid => Solid,
                };
                (fallback, Some(Reason::NoBlur))
            }
            (wanted, _) => (wanted, None),
        };
        Grant { kind: WindowKind { behind, ..self.kind }, reason }
    }
}

impl Grant {
    pub(super) fn try_blur(self, request: WindowRequest, window: &winit::window::Window) -> Self {
        if self.kind.behind == Behind::Blur && !desktop::blur(window, Behind::Blur) {
            return request.resolve(Ok(Behind::SeeThrough));
        }
        self
    }

    pub(super) fn notice(self) -> Option<Said> {
        let message = match self.reason? {
            Reason::NoBlur if self.kind.behind == Behind::SeeThrough => says::window_unblurred(),
            Reason::NoBlur => says::window_blur_solid(),
            Reason::NoCompositor | Reason::NoAlpha => says::window_opaque(),
            Reason::WindowFailed => says::window_failed(),
            #[cfg(any(windows, feature = "harness"))]
            Reason::DeviceFailed => says::window_device_failed(),
        };
        Some(message.into())
    }
}

impl super::windows::WinUi {
    pub(super) fn drawing(&self, mut kind: WindowKind) -> super::scene::Drawing {
        let fullscreen = self.surface.as_ref().is_some_and(|s| s.fullscreen());
        if fullscreen {
            kind.behind = Behind::Solid;
        }
        let resize = !fullscreen && !self.surface.as_ref().is_some_and(|s| s.window.is_maximized());
        super::scene::Drawing { kind, resize }
    }
}

impl App {
    pub(super) fn window_moved(&mut self, position: winit::dpi::PhysicalPosition<i32>) {
        self.ui_mut().cancel_move_click();
        if let Some(surface) = self.ui_mut().surface.as_mut()
            && let Some(bounds) = surface.normal_bounds()
        {
            bounds.position = Some(position);
        }
        self.workspace.set_window(self.workspace.win().window, Some((position.x, position.y)));
        self.measure_refresh();
    }

    pub(super) fn blur_capabilities_changed(&mut self) {
        let native = &mut self.ui_mut().native;
        if native.requested.kind.behind == Behind::Blur {
            native.recheck = true;
            // Even a protocol switch with the same grant needs a surface commit.
            self.redraw_now();
        }
    }

    pub(super) fn sync_window_kind(&mut self, event_loop: &ActiveEventLoop, id: WindowId) {
        let Some(ui) = self.wins.get(&id) else { return };
        let Some(view) = self.workspace.view_of(id) else { return };
        let request = view.layout.shown.as_ref().map(|layout| layout.window).unwrap_or_default();
        if ui.native.requested == request && !ui.native.recheck {
            return;
        }
        let back = self.ui_current;
        self.enter_window(id);
        self.measure();
        if !self.ui().dressing.holds_frame() {
            let result = self.prepare_window(event_loop, request);
            self.apply_window_kind(request, result);
        }
        self.enter_window(back);
    }

    pub(super) fn apply_window_kind(&mut self, request: WindowRequest, result: Result<Grant, Reason>) {
        let old = self.ui().native.granted;
        let grant = result.unwrap_or_else(|reason| Grant { kind: old.kind, reason: Some(reason) });
        let Some(surface) = self.ui().surface.as_ref() else { return };
        let window = surface.window.clone();
        if old.kind.bar != grant.kind.bar {
            platform::title_bar(&window, grant.kind.bar);
            self.workspace.win_mut().window_buttons = match grant.kind.bar {
                Bar::Shown => platform::window_buttons(&window),
                Bar::Hidden => None,
            };
        }
        self.ui_mut().native = Native { requested: request, granted: grant, recheck: false };
        if old.reason != grant.reason || old.kind != grant.kind {
            self.list_problems();
            self.redraw_now();
        }
    }

    fn prepare_window(&mut self, event_loop: &ActiveEventLoop, request: WindowRequest) -> Result<Grant, Reason> {
        let surface = self.ui().surface.as_ref().ok_or(Reason::WindowFailed)?;
        let support =
            if request.kind.behind == Behind::Solid { Behind::Solid } else { desktop::support(&surface.window)? };
        let recreate = desktop::needs_new_window(&surface.window);
        // An X11 visual or DXGI swap chain must exist before asking for its alpha modes.
        let available = Behind::possible(support, recreate || surface.alpha.is_some());
        let grant = request.resolve(available);
        let window = surface.window.clone();
        let transparent = surface.transparent();
        // A new visual must accept blur itself. Testing it on the old
        // opaque window would change that window before the swap.
        let grant = if recreate && !transparent { grant } else { grant.try_blur(request, &window) };
        if recreate && transparent != (grant.kind.behind != Behind::Solid) {
            return self.replace_surface(event_loop, request, grant);
        }
        self.update_live_window(&window, grant.kind.behind)?;
        Ok(grant)
    }

    fn update_live_window(&mut self, window: &winit::window::Window, behind: Behind) -> Result<(), Reason> {
        let old = self.ui().native.granted.kind.behind;
        let surface = self.ui().surface.as_ref().ok_or(Reason::WindowFailed)?;
        if surface.transparent() != (behind != Behind::Solid)
            && let Err(reason) = self.set_live_alpha(behind)
        {
            desktop::blur(window, old);
            return Err(reason);
        }
        if old == Behind::Blur && behind != Behind::Blur && !desktop::blur(window, behind) {
            return Err(Reason::WindowFailed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Behind::*;
    use Reason::*;

    #[test]
    fn every_window_request_against_every_capability() {
        use IfNoBlur::{SeeThrough as ClearFallback, Solid as SolidFallback};
        let requests = [
            (Solid, ClearFallback),
            (Solid, SolidFallback),
            (SeeThrough, ClearFallback),
            (SeeThrough, SolidFallback),
            (Blur, ClearFallback),
            (Blur, SolidFallback),
        ];
        let solid = (Solid, None, None);
        let clear = (SeeThrough, None, None);
        let blurred = (Blur, None, None);
        let unblurred = (SeeThrough, Some(NoBlur), Some(says::window_unblurred as fn() -> crate::language::Message));
        let opaque = (Solid, Some(NoBlur), Some(says::window_blur_solid as fn() -> crate::language::Message));
        let missing = |why| (Solid, Some(why), Some(says::window_opaque as fn() -> crate::language::Message));
        let no = || missing(NoCompositor);
        let bad = || missing(NoAlpha);
        for (platform, surface, expected) in [
            (Solid, false, [solid, solid, no(), no(), no(), no()]),
            (Solid, true, [solid, solid, no(), no(), no(), no()]),
            (SeeThrough, false, [solid, solid, bad(), bad(), bad(), bad()]),
            (Blur, false, [solid, solid, bad(), bad(), bad(), bad()]),
            (SeeThrough, true, [solid, solid, clear, clear, unblurred, opaque]),
            (Blur, true, [solid, solid, clear, clear, blurred, blurred]),
        ] {
            for ((behind, fallback), (granted, reason, notice)) in requests.into_iter().zip(expected) {
                for bar in [Bar::Shown, Bar::Hidden] {
                    let request = WindowRequest { kind: WindowKind { behind, bar }, fallback };
                    let actual = request.resolve(Behind::possible(platform, surface));
                    assert_eq!(actual.notice(), notice.map(|message| message().into()));
                    assert_eq!(
                        actual,
                        Grant { kind: WindowKind { behind: granted, bar }, reason },
                        "{request:?} on {platform:?}, alpha {surface}"
                    );
                }
            }
        }
    }
}
