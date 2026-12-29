//! What differs per platform about the window (engineering standards:
//! one module per concern, no `cfg` scattered through shared code).
//!
//! Nothing spans the top of the window. On macOS the title
//! bar is the OS's transparent one, with the window buttons over the
//! sidebar and the content under it. On Linux winit draws no decorations
//! of its own (we build it without them); the compositor or window
//! manager may add its own frame.

pub(super) mod desktop;
mod quit;

pub use quit::{QuitMenu, intercept_quit};

use super::input::{Modifier, ModifierState};
use crate::model::layout::Rect;
use crate::model::settings::OptionAsAlt;
use winit::event::Modifiers;
use winit::keyboard::ModifiersKeyState;
use winit::window::WindowAttributes;
use yori_vt::Side;

/// Which side of each modifier is held, where the OS says: macOS and
/// Windows do (so the Mac's left and right Option are told apart for
/// Option-as-Alt); X11 and Wayland report it as unknown, and the
/// sides come from the modifier keys' own presses instead.
pub fn modifier_sides(m: &Modifiers, state: &mut ModifierState) {
    let pairs = [
        (Modifier::Shift, m.lshift_state(), m.rshift_state()),
        (Modifier::Ctrl, m.lcontrol_state(), m.rcontrol_state()),
        (Modifier::Alt, m.lalt_state(), m.ralt_state()),
        (Modifier::Super, m.lsuper_state(), m.rsuper_state()),
    ];
    for (modifier, left, right) in pairs {
        match (left, right) {
            (ModifiersKeyState::Pressed, _) => state.set_side(modifier, Side::Left),
            (_, ModifiersKeyState::Pressed) => state.set_side(modifier, Side::Right),
            _ => {}
        }
    }
}

/// Whether this start is one of the checks' or the harness's, which
/// `YORI_APP_BACKGROUND=1` has open in the background.
pub fn opens_in_background() -> bool {
    std::env::var_os("YORI_APP_BACKGROUND").is_some_and(|v| v == "1")
}

/// An app opened in the background (`YORI_APP_BACKGROUND`, the checks'
/// and the harness's) never takes the focus from the person's own
/// windows. On macOS an app becomes the active one as it launches,
/// whatever its window asks, so there it launches as an accessory: no
/// Dock icon, no menu bar, never made active, its window drawn all the
/// same.
#[cfg(target_os = "macos")]
pub fn in_background<T: 'static>(event_loop: &mut winit::event_loop::EventLoopBuilder<T>, background: bool) {
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS as _};
    if background {
        event_loop.with_activation_policy(ActivationPolicy::Accessory).with_activate_ignoring_other_apps(false);
    }
}

/// Elsewhere the window's own "not active" is enough.
#[cfg(not(target_os = "macos"))]
pub fn in_background<T: 'static>(_event_loop: &mut winit::event_loop::EventLoopBuilder<T>, _background: bool) {}

/// `attributes` with this platform's window chrome.
#[cfg(target_os = "macos")]
pub fn window_attributes(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS as _;
    attributes.with_titlebar_transparent(true).with_fullsize_content_view(true).with_title_hidden(true)
}

/// Where macOS draws the window's close, minimise and full-screen buttons
/// over it (the title bar is transparent, the content under it),
/// measured from the window itself in logical pixels from its
/// top left: all three together, or `None` if none is shown. The sidebar
/// keeps its rows below them. `None` in full screen,
/// where macOS moves the buttons into a toolbar window of their own,
/// shown over the top of the screen only when the pointer goes there.
#[cfg(target_os = "macos")]
pub fn window_buttons(window: &winit::window::Window) -> Option<Rect> {
    use objc2_app_kit::{NSView, NSWindowButton, NSWindowStyleMask};
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else { return None };
    // SAFETY: winit's own view, alive while its window is; read on the
    // main thread, where winit hands the app its events.
    let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let ns_window = view.window()?;
    if ns_window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return None;
    }
    let content = ns_window.contentView()?;
    let height = content.frame().size.height;
    let mut all: Option<Rect> = None;
    for which in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] {
        let Some(button) = ns_window.standardWindowButton(which) else { continue };
        // Only a button shown in this window itself: a rectangle is
        // converted only between views of one window.
        let own =
            button.window().is_some_and(|w| objc2::rc::Retained::as_ptr(&w) == objc2::rc::Retained::as_ptr(&ns_window));
        if !own || button.isHiddenOrHasHiddenAncestor() {
            continue;
        }
        let r = button.convertRect_toView(button.bounds(), Some(&content));
        let top = if content.isFlipped() { r.origin.y } else { height - r.origin.y - r.size.height };
        let (x, y, w, h) = (r.origin.x as f32, top as f32, r.size.width as f32, r.size.height as f32);
        all = Some(match all {
            None => Rect::new(x, y, w, h),
            Some(a) => {
                let (left, top) = (a.x.min(x), a.y.min(y));
                Rect::new(left, top, a.right().max(x + w) - left, a.bottom().max(y + h) - top)
            }
        });
    }
    all
}

/// Elsewhere the OS draws no buttons over the window: winit draws no
/// decorations, and a window manager's frame is outside it.
#[cfg(not(target_os = "macos"))]
pub fn window_buttons(_window: &winit::window::Window) -> Option<Rect> {
    None
}

/// Seat macOS's close, minimise and full-screen buttons with their left
/// edge at `left` and their middle at `middle` (logical pixels from the
/// window's top left), as a floating sidebar's card wants them: inside
/// it, level with the tab strip. macOS lays them out again on a resize
/// and on leaving full screen, so this is done again after each.
#[cfg(target_os = "macos")]
pub fn seat_window_buttons(window: &winit::window::Window, left: f32, middle: f32) {
    use objc2_app_kit::{NSView, NSWindowButton};
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    let Some(RawWindowHandle::AppKit(handle)) = window.window_handle().ok().map(|h| h.as_raw()) else { return };
    // SAFETY: as `window_buttons`: winit's own view, on the main thread.
    let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let Some(ns_window) = view.window() else { return };
    let buttons: Vec<_> = [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton]
        .into_iter()
        .filter_map(|which| ns_window.standardWindowButton(which))
        .collect();
    let Some(first) = buttons.first() else { return };
    // The title bar's container holds them: as tall as twice their
    // middle, at the window's top, so they sit centred in it.
    // SAFETY: the views' parents, read on the main thread while the
    // window holds them.
    let Some(container) = (unsafe { first.superview().and_then(|bar| bar.superview()) }) else { return };
    let spacing = match buttons.get(1) {
        Some(next) => next.frame().origin.x - first.frame().origin.x,
        None => 0.0,
    };
    let button_height = first.frame().size.height;
    let mut bar = container.frame();
    bar.size.height = f64::from(2.0 * middle);
    bar.origin.y = ns_window.frame().size.height - bar.size.height;
    container.setFrame(bar);
    for (i, button) in buttons.iter().enumerate() {
        let mut at = button.frame();
        at.origin.x = f64::from(left) + i as f64 * spacing;
        at.origin.y = (bar.size.height - button_height) / 2.0;
        button.setFrameOrigin(at.origin);
    }
}

/// Elsewhere there are no OS buttons over the window to seat.
#[cfg(not(target_os = "macos"))]
pub fn seat_window_buttons(_window: &winit::window::Window, _left: f32, _middle: f32) {}

/// Once the window is made: the OS never moves it by itself. The tab
/// strip lies under the transparent title bar, where a drag would
/// otherwise move the window instead of a tab; the app moves it only from
/// the places that say so (`Target::MoveWindow`), through [`move_window`].
#[cfg(target_os = "macos")]
pub fn window_created(window: &winit::window::Window) {
    set_movable(window, false);
}

/// Move the window with the pointer, from a press on a place that moves it,
/// until the button is let go. Movable for that drag only: whether the OS
/// starts a drag it's asked for on a window that isn't movable isn't
/// documented.
#[cfg(target_os = "macos")]
pub fn move_window(window: &winit::window::Window) {
    set_movable(window, true);
    let _ = window.drag_window();
    set_movable(window, false);
}

#[cfg(target_os = "macos")]
fn set_movable(window: &winit::window::Window, movable: bool) {
    use objc2_app_kit::NSView;
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return };
    // SAFETY: winit's own content view, alive while the window is, used
    // on the main thread, where winit made it and runs its events.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    if let Some(ns_window) = view.window() {
        ns_window.setMovable(movable);
    }
}

/// Elsewhere the window manager's frame, if any, still moves the window.
#[cfg(all(not(target_os = "macos"), not(windows)))]
pub fn window_created(_window: &winit::window::Window) {}

/// On Windows: match the native title bar to the active dark/light theme.
#[cfg(windows)]
pub fn window_created(window: &winit::window::Window) {
    set_window_theme(window, true);
}

/// Apply dark or light native window chrome where the OS supports it.
#[cfg(windows)]
pub fn set_window_theme(window: &winit::window::Window, dark: bool) {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
    let hwnd = win32.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    let enabled: i32 = i32::from(dark);
    // SAFETY: `hwnd` is winit's live window handle and `enabled` is a 4-byte BOOL.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const enabled).cast(),
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// On Unix/macOS the OS or transparent title bar follows the window content.
#[cfg(not(windows))]
pub fn set_window_theme(_window: &winit::window::Window, _dark: bool) {}

/// The OS's own window tabs off: otherwise macOS adds
/// "Show Tab Bar" and "Merge All Windows" and may gather the app's windows
/// into tabs of its own, a second place for one job.
#[cfg(target_os = "macos")]
pub fn no_os_tabs(event_loop: &winit::event_loop::ActiveEventLoop) {
    use winit::platform::macos::ActiveEventLoopExtMacOS as _;
    event_loop.set_allows_automatic_window_tabbing(false);
}

/// Only macOS gathers windows into tabs of its own.
#[cfg(not(target_os = "macos"))]
pub fn no_os_tabs(_event_loop: &winit::event_loop::ActiveEventLoop) {}

/// Move the window with the pointer until the button is let go (X11's
/// and Wayland's move request; nothing without a window manager).
#[cfg(not(target_os = "macos"))]
pub fn move_window(window: &winit::window::Window) {
    let _ = window.drag_window();
}

/// Tell the window which Option keys are Alt (the setting `option_as_alt`), at
/// once and again whenever the setting changes: macOS then gives such a key its
/// own character instead of Option's (Option+E is `e`, not the acute dead key),
/// which the encoder sends after ESC.
#[cfg(target_os = "macos")]
pub fn set_option_as_alt(window: &winit::window::Window, setting: OptionAsAlt) {
    use winit::platform::macos::{OptionAsAlt as Mac, WindowExtMacOS as _};
    window.set_option_as_alt(match setting {
        OptionAsAlt::Off => Mac::None,
        OptionAsAlt::Left => Mac::OnlyLeft,
        OptionAsAlt::Right => Mac::OnlyRight,
        OptionAsAlt::Both => Mac::Both,
    });
}

/// Option-as-Alt is the Mac's: elsewhere Alt is always Alt.
#[cfg(not(target_os = "macos"))]
pub fn set_option_as_alt(_window: &winit::window::Window, _setting: OptionAsAlt) {}

/// `attributes` for the first window, which completes the launch: the desktop
/// that started the app gave it a token, and shows it as starting until a
/// window has it.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn as_the_launcher_expects(
    attributes: WindowAttributes,
    event_loop: &winit::event_loop::ActiveEventLoop,
) -> WindowAttributes {
    use winit::platform::startup_notify::{EventLoopExtStartupNotify as _, WindowAttributesExtStartupNotify as _};
    match event_loop.read_token_from_env() {
        Some(token) => attributes.with_activation_token(token),
        None => attributes,
    }
}

/// Only Linux's desktops wait for the window of what they start.
#[cfg(not(all(unix, not(target_os = "macos"))))]
pub fn as_the_launcher_expects(
    attributes: WindowAttributes,
    _: &winit::event_loop::ActiveEventLoop,
) -> WindowAttributes {
    attributes
}

/// `attributes` with this platform's window chrome.
#[cfg(not(target_os = "macos"))]
pub fn window_attributes(attributes: WindowAttributes) -> WindowAttributes {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // The app id (Wayland) and class (X11) a desktop matches windows
        // by, and so finds the installed launcher and its icon.
        use crate::install::APP_ID;
        let attributes = winit::platform::wayland::WindowAttributesExtWayland::with_name(attributes, APP_ID, APP_ID);
        winit::platform::x11::WindowAttributesExtX11::with_name(attributes, APP_ID, APP_ID)
    }
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowAttributesExtWindows as _;
        let small = winit::window::Icon::from_rgba(crate::install::icon::rgba(64), 64, 64).ok();
        let big = winit::window::Icon::from_rgba(crate::install::icon::rgba(256), 256, 256).ok();
        attributes.with_window_icon(small).with_taskbar_icon(big).with_undecorated_shadow(true)
    }
    #[cfg(not(any(unix, windows)))]
    {
        attributes
    }
}

/// This machine's name until its daemon says it: the host name's first
/// part, or "this machine" when the OS gives none.
pub(super) fn machine_name() -> String {
    #[cfg(unix)]
    let name = {
        let mut buf = [0u8; 256];
        // SAFETY: gethostname writes at most `buf.len()` bytes into `buf`.
        let ok = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } == 0;
        if ok {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            String::from_utf8_lossy(&buf[..end]).to_string()
        } else {
            String::new()
        }
    };
    #[cfg(not(unix))]
    let name = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default();
    if name.is_empty() { "this machine".into() } else { name.split('.').next().unwrap_or(&name).to_string() }
}

/// Keep the full-size content view even when the three buttons go away.
#[cfg(target_os = "macos")]
pub(super) fn title_bar(window: &winit::window::Window, bar: crate::model::layouts::window::Bar) {
    use objc2_app_kit::{NSView, NSWindowButton};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return };
    // SAFETY: winit owns this live view and calls us on the main thread.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let Some(native) = view.window() else { return };
    for which in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] {
        if let Some(button) = native.standardWindowButton(which) {
            button.setHidden(bar == crate::model::layouts::window::Bar::Hidden);
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn title_bar(window: &winit::window::Window, bar: crate::model::layouts::window::Bar) {
    window.set_decorations(bar == crate::model::layouts::window::Bar::Shown);
}
