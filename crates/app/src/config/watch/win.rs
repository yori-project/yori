//! Windows config folder watcher using `ReadDirectoryChangesW` and a
//! manual-reset wake event handle (Gate M9e).

use super::{Loaded, SETTLE, Woke};
use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_DIR_NAME,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadDirectoryChangesW,
};
use windows_sys::Win32::System::IO::{CancelIo, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, ResetEvent, SetEvent, WaitForMultipleObjects};

/// RAII wrapper around a Win32 `HANDLE` safe to share across threads (used for
/// manual-reset event handles).
struct OwnedHandle(HANDLE);

// SAFETY: Win32 event handles can be signaled (`SetEvent`) from any thread.
unsafe impl Send for OwnedHandle {}
// SAFETY: `SetEvent` is thread-safe on Win32 event handles.
unsafe impl Sync for OwnedHandle {}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            // SAFETY: owned valid Win32 handle.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

/// Wakes the config thread from the window's thread via a Win32 Event.
#[derive(Clone)]
pub struct Waker {
    event: Arc<OwnedHandle>,
    stop: Arc<AtomicBool>,
}

impl Waker {
    /// Wake the thread to look at its requests.
    pub fn wake(&self) {
        // SAFETY: valid manual-reset event handle owned by `Arc`.
        unsafe {
            let _ = SetEvent(self.event.0);
        }
    }

    /// Stop the thread.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.wake();
    }
}

/// Watches the config folder and its `themes/` subtree via `ReadDirectoryChangesW`.
pub struct Watcher {
    waker: Waker,
    dir: Option<OwnedHandle>,
    io_event: Option<OwnedHandle>,
    buffer: Vec<u8>,
}

impl Watcher {
    pub fn new(config: &Path) -> std::io::Result<Watcher> {
        // SAFETY: manual-reset, initially non-signaled anonymous event.
        let wake = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if wake.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let waker = Waker { event: Arc::new(OwnedHandle(wake)), stop: Arc::new(AtomicBool::new(false)) };
        let dir = open_watch_dir(config);
        // SAFETY: manual-reset event for overlapped directory change I/O.
        let io_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        let io_event = (!io_event.is_null()).then_some(OwnedHandle(io_event));
        Ok(Watcher { waker, dir, io_event, buffer: vec![0u8; 16 * 1024] })
    }

    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// `ReadDirectoryChangesW` with `watch_subtree = true` covers `themes/`
    /// automatically; no per-file handles are required.
    pub fn watch_files(&mut self, _config: &Path, _loaded: &Loaded) {}

    /// Sleep until the folder changes or the window asks, or it is `until`.
    pub fn wait(&mut self, until: Option<std::time::Instant>) -> Woke {
        let mut changed: Option<std::time::Instant> = None;
        loop {
            if self.waker.stop.load(Ordering::SeqCst) {
                return Woke::Stop;
            }
            if changed.is_some_and(|at| at.elapsed() > 10 * SETTLE) {
                return Woke::Changed;
            }
            let left = until.map(|at| at.saturating_duration_since(std::time::Instant::now()));
            let timeout = changed.map(|_| SETTLE).or(left);
            let timeout_ms = timeout.map_or(INFINITE, |d| d.as_millis().min(u128::from(INFINITE - 1)) as u32);
            match self.wait_once(timeout_ms) {
                WaitOutcome::Changed => {
                    changed.get_or_insert_with(std::time::Instant::now);
                }
                WaitOutcome::Woken => {
                    // SAFETY: valid manual-reset wake event handle.
                    unsafe {
                        let _ = ResetEvent(self.waker.event.0);
                    }
                    if self.waker.stop.load(Ordering::SeqCst) {
                        return Woke::Stop;
                    }
                    return if changed.is_some() { Woke::Changed } else { Woke::Asked };
                }
                WaitOutcome::Timeout => return if changed.is_some() { Woke::Changed } else { Woke::Asked },
            }
        }
    }

    fn wait_once(&mut self, timeout_ms: u32) -> WaitOutcome {
        let (Some(dir), Some(io_ev)) = (&self.dir, &self.io_event) else {
            return wait_event_only(self.waker.event.0, timeout_ms);
        };
        // SAFETY: reset the overlapped I/O event before issuing a new watch.
        unsafe {
            let _ = ResetEvent(io_ev.0);
        }
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = io_ev.0;
        let filter = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_LAST_WRITE;
        let mut bytes: u32 = 0;
        // SAFETY: `self.buffer` and `overlapped` live until the I/O finishes or
        // is cancelled and drained before returning from `wait_once`.
        let issued = unsafe {
            ReadDirectoryChangesW(
                dir.0,
                self.buffer.as_mut_ptr().cast(),
                self.buffer.len() as u32,
                1, // watch subtree (`themes\`)
                filter,
                &mut bytes,
                &mut overlapped,
                None,
            )
        };
        if issued == 0 && unsafe { GetLastError() } != ERROR_IO_PENDING {
            return wait_event_only(self.waker.event.0, timeout_ms);
        }
        let handles = [self.waker.event.0, io_ev.0];
        // SAFETY: two valid Win32 event handles.
        let waited = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, timeout_ms) };
        if waited == WAIT_OBJECT_0 + 1 {
            let mut transferred: u32 = 0;
            // SAFETY: overlapped operation signaled `io_ev`.
            let _ = unsafe { GetOverlappedResult(dir.0, &overlapped, &mut transferred, 1) };
            return WaitOutcome::Changed;
        }
        // Cancel pending I/O and wait for it to drain before dropping `overlapped`
        // and releasing `&mut self.buffer`.
        // SAFETY: `dir.0` and `overlapped` are valid for this thread's pending I/O.
        unsafe {
            CancelIo(dir.0);
            let mut transferred: u32 = 0;
            if GetOverlappedResult(dir.0, &overlapped, &mut transferred, 1) == 0
                && GetLastError() == ERROR_IO_INCOMPLETE
            {
                let _ = GetOverlappedResult(dir.0, &overlapped, &mut transferred, 1);
            }
        }
        if waited == WAIT_OBJECT_0 { WaitOutcome::Woken } else { WaitOutcome::Timeout }
    }
}

enum WaitOutcome {
    Changed,
    Woken,
    Timeout,
}

fn wait_event_only(event: HANDLE, timeout_ms: u32) -> WaitOutcome {
    let handles = [event];
    // SAFETY: one valid Win32 event handle.
    match unsafe { WaitForMultipleObjects(1, handles.as_ptr(), 0, timeout_ms) } {
        WAIT_OBJECT_0 => WaitOutcome::Woken,
        WAIT_TIMEOUT => WaitOutcome::Timeout,
        _ => WaitOutcome::Timeout,
    }
}

fn open_watch_dir(dir: &Path) -> Option<OwnedHandle> {
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: NUL-terminated UTF-16 path; opens directory for change notifications.
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
            std::ptr::null_mut(),
        )
    };
    (handle != INVALID_HANDLE_VALUE && !handle.is_null()).then_some(OwnedHandle(handle))
}
