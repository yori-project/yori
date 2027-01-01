use wayland_client::backend::{Backend, ObjectId};
use wayland_client::protocol::wl_registry;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy as _, QueueHandle};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::{self, XdgActivationV1};

#[derive(Default)]
struct State {
    activation: Option<XdgActivationV1>,
}

/// Activate `window` with `token`, if it is a Wayland window (`false`
/// otherwise). A round trip to the compositor: only on a click.
pub fn activate(window: &winit::window::Window, token: &str) -> Result<bool, String> {
    use winit::raw_window_handle::{HasDisplayHandle as _, HasWindowHandle as _, RawDisplayHandle, RawWindowHandle};
    let display = window.display_handle().map_err(|e| e.to_string())?.as_raw();
    let surface = window.window_handle().map_err(|e| e.to_string())?.as_raw();
    let (RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(s)) = (display, surface) else {
        return Ok(false);
    };
    // SAFETY: winit's own display, which outlives its window.
    let backend = unsafe { Backend::from_foreign_display(d.display.as_ptr().cast()) };
    let conn = Connection::from_backend(backend);
    let mut queue = conn.new_event_queue::<State>();
    conn.display().get_registry(&queue.handle(), ());
    let mut state = State::default();
    queue.roundtrip(&mut state).map_err(|e| format!("the compositor's connection: {e}"))?;
    let Some(activation) = state.activation.take() else {
        return Err("this compositor can't bring a window forward (it has no xdg-activation)".into());
    };
    // SAFETY: the window's own surface, alive while the window is.
    let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), s.surface.as_ptr().cast()) }
        .map_err(|e| format!("the window's surface: {e}"))?;
    let surface = WlSurface::from_id(&conn, id).map_err(|e| format!("the window's surface: {e}"))?;
    activation.activate(token.to_string(), &surface);
    activation.destroy();
    conn.flush().map_err(|e| format!("the compositor's connection: {e}"))?;
    Ok(true)
}

/// Mark `window` as wanting attention, if it is a Wayland window: what a
/// compositor allows one that has no token.
pub fn ask_for_attention(window: &winit::window::Window) {
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    if window.window_handle().is_ok_and(|h| matches!(h.as_raw(), RawWindowHandle::Wayland(_))) {
        window.request_user_attention(Some(winit::window::UserAttentionType::Informational));
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut State,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<State>,
    ) {
        if let wl_registry::Event::Global { name, interface, .. } = event
            && interface == XdgActivationV1::interface().name
            && state.activation.is_none()
        {
            state.activation = Some(registry.bind::<XdgActivationV1, _, _>(name, 1, qh, ()));
        }
    }
}

impl Dispatch<XdgActivationV1, ()> for State {
    fn event(
        _: &mut State,
        _: &XdgActivationV1,
        _: xdg_activation_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
    }
}
