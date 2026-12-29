// Modified by Yori (see vendor/winit/YORI_PATCHES.md).
//! The compositor announces blur when the manager binds and when support changes.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use sctk::compositor::{CompositorState, Region};
use sctk::reexports::client::globals::GlobalList;
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{delegate_noop, Connection, Dispatch, QueueHandle, WEnum};
use sctk::reexports::protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{Capability, Event, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
};

use crate::platform_impl::wayland::state::WinitState;

#[derive(Clone, Debug)]
pub struct Effects {
    manager: ExtBackgroundEffectManagerV1,
    blur: Arc<AtomicBool>,
}

impl Effects {
    pub fn bind(globals: &GlobalList, queue: &QueueHandle<WinitState>) -> Option<Self> {
        let blur = Arc::new(AtomicBool::new(false));
        let manager = globals.bind(queue, 1..=1, blur.clone()).ok()?;
        Some(Self { manager, blur })
    }

    pub fn supports_blur(&self) -> bool {
        self.blur.load(Ordering::Relaxed)
    }

    pub fn blur(
        &self,
        compositor: &CompositorState,
        surface: &WlSurface,
        queue: &QueueHandle<WinitState>,
    ) -> Option<ExtBackgroundEffectSurfaceV1> {
        let region = Region::new(compositor).ok()?;
        region.add(0, 0, i32::MAX, i32::MAX);
        let effect = self.manager.get_background_effect(surface, queue, ());
        effect.set_blur_region(Some(region.wl_region()));
        Some(effect)
    }
}

impl Dispatch<ExtBackgroundEffectManagerV1, Arc<AtomicBool>> for WinitState {
    fn event(
        state: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        event: Event,
        blur: &Arc<AtomicBool>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Event::Capabilities { flags } = event {
            let flags = match flags {
                WEnum::Value(flags) => flags,
                WEnum::Unknown(bits) => Capability::from_bits_truncate(bits),
            };
            let enabled = flags.contains(Capability::Blur);
            if blur.swap(enabled, Ordering::Relaxed) != enabled {
                for &id in state.windows.get_mut().keys() {
                    state.events_sink.push_window_event(crate::event::WindowEvent::BlurCapabilitiesChanged, id);
                }
                state.dispatched_events = true;
            }
        }
    }
}

delegate_noop!(WinitState: ExtBackgroundEffectSurfaceV1);
