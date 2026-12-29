//! Native capabilities independent of the GPU. Query only for layouts
//! that let the desktop show through.
use crate::model::layouts::window::Behind;
use crate::ui::window_kind::Reason;
use winit::window::{Window, WindowAttributes};

#[cfg(target_os = "linux")]
mod x11;

#[cfg(target_os = "linux")]
pub(in crate::ui) fn support(window: &Window) -> Result<Behind, Reason> {
    use winit::platform::wayland::WindowExtWayland;
    if x11::id(window).is_some() {
        return x11::support().map_err(|why| {
            eprintln!("yori-app: checking transparency: {why}");
            Reason::NoAlpha
        });
    }
    Ok(if window.blur_supported() { Behind::Blur } else { Behind::SeeThrough })
}

#[cfg(target_os = "macos")]
pub(in crate::ui) fn support(_: &Window) -> Result<Behind, Reason> {
    Ok(Behind::Blur)
}

#[cfg(windows)]
pub(in crate::ui) fn support(_: &Window) -> Result<Behind, Reason> {
    Ok(windows_support())
}

#[cfg(windows)]
pub(in crate::ui) fn windows_support() -> Behind {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    const FIRST_SYSTEM_BACKDROP: u32 = 22621;
    let mut version =
        OSVERSIONINFOW { dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    // SAFETY: initialized, correctly sized OSVERSIONINFOW lives through the call.
    let status = unsafe { RtlGetVersion(&mut version) };
    if status == 0 && version.dwBuildNumber >= FIRST_SYSTEM_BACKDROP { Behind::Blur } else { Behind::SeeThrough }
}

pub(in crate::ui) fn needs_new_window(window: &Window) -> bool {
    #[cfg(target_os = "linux")]
    return x11::id(window).is_some();
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        cfg!(windows)
    }
}

pub(in crate::ui) fn transparent(attributes: WindowAttributes) -> WindowAttributes {
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowAttributesExtWindows;
        attributes.with_no_redirection_bitmap(true)
    }
    #[cfg(not(windows))]
    attributes.with_transparent(true)
}

pub(in crate::ui) fn blur(window: &Window, behind: Behind) -> bool {
    let enabled = behind == Behind::Blur;
    #[cfg(target_os = "linux")]
    if let Some(id) = x11::id(window) {
        #[cfg(feature = "harness")]
        if enabled && crate::ui::surface::fault("blur") {
            return false;
        }
        if let Err(why) = x11::blur(id, enabled) {
            eprintln!("yori-app: setting window blur: {why}");
            return false;
        }
        return true;
    }
    #[cfg(windows)]
    {
        use winit::platform::windows::{BackdropType, WindowExtWindows};
        window.set_system_backdrop(if enabled { BackdropType::TransientWindow } else { BackdropType::Auto })
    }
    #[cfg(target_os = "linux")]
    {
        use winit::platform::wayland::WindowExtWayland;
        window.try_set_blur(enabled)
    }
    #[cfg(target_os = "macos")]
    {
        window.set_blur(enabled);
        true
    }
}

#[cfg(target_os = "linux")]
pub(in crate::ui) fn inactive(window: &Window) -> Result<(), Reason> {
    if let Some(id) = x11::id(window) {
        x11::inactive(id).map_err(|why| {
            eprintln!("yori-app: preventing automatic activation: {why}");
            Reason::WindowFailed
        })?;
    }
    Ok(())
}

pub(in crate::ui) fn restore_focus(old: &Window, new: &Window) {
    #[cfg(target_os = "linux")]
    if let (Some(before), Some(after)) = (x11::id(old), x11::id(new)) {
        if let Err(why) = x11::transfer_focus(before, after, new) {
            eprintln!("yori-app: transferring window focus: {why}");
        }
        return;
    }
    #[cfg(windows)]
    if !foreground(old) {
        return;
    }
    if old.has_focus() {
        new.focus_window();
    }
}

#[cfg(windows)]
fn foreground(window: &Window) -> bool {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = window.window_handle() else { return false };
    let RawWindowHandle::Win32(native) = handle.as_raw() else { return false };
    // A focus change can precede its queued event during GPU initialization.
    // SAFETY: only compares the foreground handle, never dereferences it.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() as isize == native.hwnd.get() }
}
