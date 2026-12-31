//! Background stdout reader, POSIX SHM frame mapper, and graceful teardown for
//! `YoriBrowser` helper processes.

use super::browser_host::BrowserHostEvent;
use super::event_loop::send;
use super::user_event::UserEvent;
use crate::model::browser::protocol::{HelperMsg, HostMsg};
use crate::model::browser::state::BrowserNotice;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::{Child, ChildStdin, ChildStdout};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use winit::event_loop::EventLoopProxy;

/// How often a helper told to quit is asked after, and how many times before
/// it is ended.
const STOP_CHECK_EVERY: Duration = Duration::from_millis(20);
const STOP_CHECKS: u32 = 10;

/// The longest [`stop_helper`] waits for a helper to quit by itself.
pub(super) const HELPER_STOPS_WITHIN: Duration = STOP_CHECK_EVERY.saturating_mul(STOP_CHECKS);

/// Pick a free ephemeral port on loopback for the isolated Agent CDP listener.
pub(super) fn pick_free_loopback_port() -> Option<u16> {
    let l = TcpListener::bind(("127.0.0.1", 0)).ok()?;
    let port = l.local_addr().ok()?.port();
    drop(l);
    Some(port)
}

/// Extract the target browser tab id from a host protocol command.
pub(super) fn msg_browser_id(msg: &HostMsg) -> Option<u64> {
    match msg {
        HostMsg::Create { id, .. }
        | HostMsg::Navigate { id, .. }
        | HostMsg::Reload { id }
        | HostMsg::Back { id }
        | HostMsg::Forward { id }
        | HostMsg::Resize { id, .. }
        | HostMsg::Focus { id, .. }
        | HostMsg::MouseMove { id, .. }
        | HostMsg::MouseButton { id, .. }
        | HostMsg::MouseWheel { id, .. }
        | HostMsg::Key { id, .. }
        | HostMsg::Edit { id, .. }
        | HostMsg::ImeCommit { id, .. }
        | HostMsg::Close { id } => Some(*id),
        HostMsg::Quit => None,
    }
}

/// Gracefully ask a `YoriBrowser` child process to quit, falling back to kill.
pub(super) fn stop_helper(mut child: Child, mut stdin: ChildStdin) {
    let _ = writeln!(stdin, "{{\"op\":\"quit\"}}");
    let _ = stdin.flush();
    drop(stdin);
    for _ in 0..STOP_CHECKS {
        if child.try_wait().ok().flatten().is_some() {
            return;
        }
        std::thread::sleep(STOP_CHECK_EVERY);
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Read NDJSON helper messages from `stdout`, copying BGRA8888 frames out of
/// POSIX shared memory and forwarding events to the UI event loop.
pub(super) fn read_helper_stdout(stdout: ChildStdout, is_agent: bool, tx: Arc<Mutex<EventLoopProxy<UserEvent>>>) {
    let reader = BufReader::new(stdout);
    for line in reader.lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<HelperMsg>(&line) else { continue };
        match &msg {
            HelperMsg::Frame { id, width, height, shm, .. } => {
                if let Some(bgra) = read_frame_shm(shm, *width, *height) {
                    send(
                        &tx,
                        UserEvent::Browser(BrowserHostEvent::Frame { id: *id, width: *width, height: *height, bgra }),
                    );
                }
                send(&tx, UserEvent::Browser(BrowserHostEvent::Notice(BrowserNotice::Helper(msg))));
            }
            HelperMsg::Closed { id } => {
                let id = *id;
                send(&tx, UserEvent::Browser(BrowserHostEvent::Closed(id)));
                send(&tx, UserEvent::Browser(BrowserHostEvent::Notice(BrowserNotice::Helper(msg))));
            }
            _ => {
                send(&tx, UserEvent::Browser(BrowserHostEvent::Notice(BrowserNotice::Helper(msg))));
            }
        }
    }
    send(&tx, UserEvent::Browser(BrowserHostEvent::HelperExited { is_agent }));
}

#[cfg(unix)]
fn shm_byte_len(name: &str, width: u32, height: u32) -> Option<usize> {
    let byte_len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    (byte_len > 0 && byte_len <= 64 * 1024 * 1024 && name.starts_with("/yb-")).then_some(byte_len)
}

#[cfg(unix)]
fn read_frame_shm(name: &str, width: u32, height: u32) -> Option<Vec<u8>> {
    use std::ffi::CString;
    let byte_len = shm_byte_len(name, width, height)?;
    let cname = CString::new(name).ok()?;
    // SAFETY: `cname` is a valid NUL-terminated POSIX shm name; `fstat` verifies
    // the backing size >= `byte_len` before mapping to prevent SIGBUS, fd is closed
    // before return, and the mmap region is unmapped after copying `byte_len` bytes.
    unsafe {
        let fd = libc::shm_open(cname.as_ptr(), libc::O_RDONLY, 0);
        if fd < 0 {
            return None;
        }
        let mut st: libc::stat = std::mem::zeroed();
        if libc::fstat(fd, &mut st) != 0 || st.st_size < 0 || (st.st_size as usize) < byte_len {
            libc::close(fd);
            return None;
        }
        let ptr = libc::mmap(std::ptr::null_mut(), byte_len, libc::PROT_READ, libc::MAP_SHARED, fd, 0);
        libc::close(fd);
        if ptr == libc::MAP_FAILED || ptr.is_null() {
            return None;
        }
        let out = std::slice::from_raw_parts(ptr as *const u8, byte_len).to_vec();
        libc::munmap(ptr, byte_len);
        Some(out)
    }
}

#[cfg(windows)]
fn read_frame_shm(name: &str, width: u32, height: u32) -> Option<Vec<u8>> {
    use std::ffi::CString;
    const FILE_MAP_READ: u32 = 0x0004;
    #[repr(C)]
    struct MemoryBasicInformation {
        base_address: *mut std::ffi::c_void,
        allocation_base: *mut std::ffi::c_void,
        allocation_protect: u32,
        partition_id: u16,
        _pad: u16,
        region_size: usize,
        state: u32,
        protect: u32,
        mem_type: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenFileMappingA(desired_access: u32, inherit: i32, name: *const i8) -> *mut std::ffi::c_void;
        fn MapViewOfFile(
            mapping: *mut std::ffi::c_void,
            desired_access: u32,
            hi: u32,
            lo: u32,
            bytes: usize,
        ) -> *const u8;
        fn UnmapViewOfFile(base: *const u8) -> i32;
        fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
        fn VirtualQuery(address: *const u8, info: *mut MemoryBasicInformation, len: usize) -> usize;
    }

    let byte_len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if byte_len == 0 || byte_len > 64 * 1024 * 1024 || !name.starts_with("Local\\yori-browser-") {
        return None;
    }
    let cname = CString::new(name).ok()?;
    // SAFETY: Calls standard Win32 section mapping APIs, checks mapped region
    // size via `VirtualQuery` before reading, and unmaps/closes before returning.
    unsafe {
        let handle = OpenFileMappingA(FILE_MAP_READ, 0, cname.as_ptr());
        if handle.is_null() {
            return None;
        }
        let ptr = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, byte_len);
        if ptr.is_null() {
            CloseHandle(handle);
            return None;
        }
        let mut info: MemoryBasicInformation = std::mem::zeroed();
        let queried = VirtualQuery(ptr, &mut info, std::mem::size_of::<MemoryBasicInformation>());
        let out = if queried != 0 && info.region_size >= byte_len {
            Some(std::slice::from_raw_parts(ptr, byte_len).to_vec())
        } else {
            None
        };
        UnmapViewOfFile(ptr);
        CloseHandle(handle);
        out
    }
}

#[cfg(not(any(unix, windows)))]
fn read_frame_shm(_name: &str, _width: u32, _height: u32) -> Option<Vec<u8>> {
    None
}
