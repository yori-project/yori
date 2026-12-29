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
    #[cfg(windows)]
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
    pub(super) fn notice(self) -> Option<Said> {
        let message = match self.reason? {
            Reason::NoBlur if self.kind.behind == Behind::SeeThrough => says::window_unblurred(),
            Reason::NoBlur => says::window_blur_solid(),
            Reason::NoCompositor | Reason::NoAlpha => says::window_opaque(),
            Reason::WindowFailed => says::window_failed(),
            #[cfg(windows)]
            Reason::DeviceFailed => says::window_device_failed(),
        };
        Some(message.into())
    }
}

impl super::windows::WinUi {
    pub(super) fn drawing_kind(&self) -> WindowKind {
        let kind = self.native.granted.kind;
        if kind.behind != Behind::Solid && self.surface.as_ref().is_some_and(|s| s.window.fullscreen().is_some()) {
            WindowKind { behind: Behind::Solid, ..kind }
        } else {
            kind
        }
    }
}

impl App {
    pub(super) fn sync_window_kind(&mut self, event_loop: &ActiveEventLoop, id: WindowId) {
        let Some(ui) = self.wins.get(&id) else { return };
        let Some(view) = self.workspace.view_of(id) else { return };
        let request = view.layout.shown.as_ref().map(|layout| layout.window).unwrap_or_default();
        if ui.native.requested == request && !ui.native.recheck {
            return;
        }
        let back = self.ui_current;
        self.enter_window(id);
        let result = self.prepare_window(event_loop, request);
        self.apply_window_kind(request, result);
        self.enter_window(back);
    }

    pub(super) fn apply_window_kind(&mut self, request: WindowRequest, result: Result<Grant, Reason>) {
        let old = self.ui().native.granted;
        let grant = result.unwrap_or_else(|reason| Grant {
            kind: WindowKind { behind: Behind::Solid, ..request.kind },
            reason: Some(reason),
        });
        let Some(surface) = self.ui().surface.as_ref() else { return };
        let window = surface.window.clone();
        let new_window = surface.previous.is_some();
        if new_window || old.kind.bar != grant.kind.bar {
            platform::title_bar(&window, grant.kind.bar);
            self.workspace.win_mut().window_buttons = match grant.kind.bar {
                Bar::Shown => platform::window_buttons(&window),
                Bar::Hidden => None,
            };
        }
        let was_blurred = !new_window && old.kind.behind == Behind::Blur;
        if was_blurred != (grant.kind.behind == Behind::Blur) {
            desktop::blur(&window, grant.kind.behind);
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
        let transparent = grant.kind.behind != Behind::Solid;
        if transparent != surface.transparent() {
            if recreate {
                self.replace_surface(event_loop, grant.kind)?;
            } else {
                self.set_live_alpha(grant.kind.behind)?;
            }
        }
        Ok(grant)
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
