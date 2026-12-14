//! Win32 Caps Lock and Num Lock state via `GetKeyState` (Gate M9e).

use super::LockState;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL, VK_NUMLOCK};

/// Read the current toggle state (low bit) of Caps Lock and Num Lock.
pub(super) fn now() -> LockState {
    // SAFETY: `GetKeyState` takes a virtual-key code and returns its state.
    let caps = unsafe { GetKeyState(i32::from(VK_CAPITAL)) & 1 != 0 };
    let num = unsafe { GetKeyState(i32::from(VK_NUMLOCK)) & 1 != 0 };
    LockState { caps, num }
}
