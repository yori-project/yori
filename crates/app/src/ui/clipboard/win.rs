//! Native Win32 clipboard (`CF_UNICODETEXT`) for copy and paste (Gate M9e).

use super::{MAX_PASTE, READ_TIMEOUT, too_big};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

/// Open the Win32 clipboard, retrying briefly while another window holds it,
/// up to [`READ_TIMEOUT`].
struct ClipboardGuard;

impl ClipboardGuard {
    fn open() -> Result<ClipboardGuard, String> {
        let deadline = Instant::now() + READ_TIMEOUT;
        loop {
            // SAFETY: null HWND associates the clipboard with the current task.
            if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                return Ok(ClipboardGuard);
            }
            if Instant::now() >= deadline {
                return Err("the clipboard is busy: try again in a moment".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        // SAFETY: paired with a successful `OpenClipboard`.
        unsafe {
            CloseClipboard();
        }
    }
}

pub(super) struct Backend;

impl Backend {
    pub(super) fn open() -> Result<Backend, String> {
        Ok(Backend)
    }

    pub(super) fn write(&self, text: &str) -> Result<(), String> {
        let _guard = ClipboardGuard::open()?;
        // SAFETY: clipboard is open by this thread.
        if unsafe { EmptyClipboard() } == 0 {
            return Err(format!("copying: {}", std::io::Error::last_os_error()));
        }
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        wide.push(0);
        let bytes = wide.len().checked_mul(2).ok_or_else(|| "copying: text is too large".to_string())?;
        // SAFETY: allocates a movable global memory block of `bytes` bytes.
        let mem = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) };
        if mem.is_null() {
            return Err("copying: out of memory".into());
        }
        // SAFETY: `mem` is a valid non-null HGLOBAL just allocated above.
        let ptr = unsafe { GlobalLock(mem) }.cast::<u16>();
        if ptr.is_null() {
            return Err("copying: couldn't lock clipboard memory".into());
        }
        // SAFETY: `ptr` points to `wide.len()` writable `u16` elements.
        unsafe {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            GlobalUnlock(mem);
        }
        // SAFETY: on success, the OS takes ownership of `mem`.
        let set: HANDLE = unsafe { SetClipboardData(u32::from(CF_UNICODETEXT), mem) };
        if set.is_null() {
            return Err(format!("copying: {}", std::io::Error::last_os_error()));
        }
        Ok(())
    }

    pub(super) fn read(&self) -> Result<String, String> {
        let _guard = ClipboardGuard::open()?;
        // SAFETY: clipboard is open; returns null if CF_UNICODETEXT is absent.
        let handle = unsafe { GetClipboardData(u32::from(CF_UNICODETEXT)) };
        if handle.is_null() {
            return Ok(String::new());
        }
        // SAFETY: `handle` is owned by the clipboard while it remains open.
        let size_bytes = unsafe { GlobalSize(handle) };
        // UTF-16 is at most 2 bytes per ASCII byte; bound raw allocation size
        // before decoding so a huge clipboard is rejected immediately.
        if size_bytes > MAX_PASTE.saturating_mul(2).saturating_add(2) {
            return Err(too_big());
        }
        // SAFETY: locks the clipboard's HGLOBAL for reading.
        let ptr = unsafe { GlobalLock(handle) }.cast::<u16>();
        if ptr.is_null() {
            return Ok(String::new());
        }
        let max_units = size_bytes / 2;
        // SAFETY: `ptr` is valid for `max_units` u16 values while locked.
        let slice = unsafe { std::slice::from_raw_parts(ptr, max_units) };
        let len = slice.iter().position(|&u| u == 0).unwrap_or(slice.len());
        let text = String::from_utf16_lossy(&slice[..len]);
        // SAFETY: paired with `GlobalLock` above.
        unsafe {
            GlobalUnlock(handle);
        }
        if text.len() > MAX_PASTE {
            return Err(too_big());
        }
        Ok(text)
    }
}
