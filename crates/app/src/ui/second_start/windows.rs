//! The running app found by its windows, since Windows has no automation
//! socket: each carries a property named after the app's folder while the app
//! runs. The start raises the window itself, so the running app is asked for
//! nothing; Windows lets it, as the program the person just started.

use super::{ANSWERS_WITHIN, Answer};
use crate::paths::Paths;
use crate::ui::platform;
use sha2::Digest as _;
use std::os::windows::ffi::OsStrExt as _;
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetPropW, IsIconic, IsWindow, RemovePropW, SMTO_ABORTIFHUNG, SW_RESTORE, SendMessageTimeoutW,
    SetForegroundWindow, SetPropW, ShowWindowAsync, WM_NULL,
};
use windows_sys::core::BOOL;
use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};

/// Raise the front window of the app that has `paths`' folder.
pub fn ask(paths: &Paths) -> Answer {
    let Some(window) = front_window(&property(paths)) else { return Answer::Nobody };
    if !answers(window) {
        // SAFETY: a handle is only looked up, whatever it names by now.
        return if unsafe { IsWindow(window) } == 0 { Answer::Nobody } else { Answer::None };
    }
    if !platform::opens_in_background() {
        // SAFETY: as above; both only change how the window is shown.
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindowAsync(window, SW_RESTORE);
            }
            SetForegroundWindow(window);
        }
    }
    Answer::Raised
}

/// Have `window` found by a second start while the app is `running`.
pub fn mark(window: &winit::window::Window, paths: &Paths, running: bool) {
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
    let hwnd = win32.hwnd.get() as HWND;
    let name = property(paths);
    // SAFETY: winit's live window, and a name that ends in a zero. The value
    // is never followed, only seen not to be null.
    unsafe {
        if running {
            SetPropW(hwnd, name.as_ptr(), std::ptr::dangling_mut());
        } else {
            RemovePropW(hwnd, name.as_ptr());
        }
    }
}

/// The name of the property on the windows of the app that has `paths`'
/// folder, ending in a zero.
fn property(paths: &Paths) -> Vec<u16> {
    let folder: Vec<u8> = paths.app_home.as_os_str().encode_wide().flat_map(u16::to_le_bytes).collect();
    let id: String = sha2::Sha256::digest(&folder).iter().take(8).map(|byte| format!("{byte:02x}")).collect();
    format!("yori-app-{id}\0").encode_utf16().collect()
}

/// Whether `window`'s thread answers.
fn answers(window: HWND) -> bool {
    let within = u32::try_from(ANSWERS_WITHIN.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: a message that does nothing, with no pointer in it.
    unsafe { SendMessageTimeoutW(window, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, within, std::ptr::null_mut()) != 0 }
}

struct Search<'a> {
    property: &'a [u16],
    found: Option<HWND>,
}

/// The frontmost window that has `property`.
fn front_window(property: &[u16]) -> Option<HWND> {
    let mut search = Search { property, found: None };
    // SAFETY: `search` outlives the call, which ends before this returns.
    unsafe { EnumWindows(Some(look_at), (&raw mut search) as LPARAM) };
    search.found
}

/// Told of each window, front to back; no more after a zero.
///
/// # Safety
///
/// `search` is the [`Search`] that [`front_window`] passes.
unsafe extern "system" fn look_at(window: HWND, search: LPARAM) -> BOOL {
    // SAFETY: as above; the name in it ends in a zero.
    let search = unsafe { &mut *(search as *mut Search) };
    // SAFETY: as above.
    if unsafe { GetPropW(window, search.property.as_ptr()) }.is_null() {
        return 1;
    }
    search.found = Some(window);
    0
}
