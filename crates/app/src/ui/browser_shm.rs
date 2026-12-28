//! Background stdout reader, POSIX SHM frame mapper, and graceful teardown for
//! `YoriBrowser` helper processes.

use super::browser_host::BrowserHostEvent;
use super::event_loop::send;
use super::user_event::UserEvent;
use crate::model::browser::protocol::HelperMsg;
use crate::model::browser::state::BrowserNotice;
use std::io::{BufRead, BufReader, Write};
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
                if let Some(bgra) = read_posix_shm(shm, *width, *height) {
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
fn read_posix_shm(name: &str, width: u32, height: u32) -> Option<Vec<u8>> {
    use std::ffi::CString;
    let byte_len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if byte_len == 0 || byte_len > 64 * 1024 * 1024 {
        return None;
    }
    let cname = CString::new(name).ok()?;
    // SAFETY: `cname` is a valid NUL-terminated POSIX shm name; fd is closed before return,
    // and the mmap region is unmapped after copying `byte_len` bytes.
    unsafe {
        let fd = libc::shm_open(cname.as_ptr(), libc::O_RDONLY, 0);
        if fd < 0 {
            return None;
        }
        let ptr = libc::mmap(std::ptr::null_mut(), byte_len, libc::PROT_READ, libc::MAP_SHARED, fd, 0);
        libc::close(fd);
        if ptr == libc::MAP_FAILED || ptr.is_null() {
            return None;
        }
        let slice = std::slice::from_raw_parts(ptr as *const u8, byte_len);
        let out = slice.to_vec();
        libc::munmap(ptr, byte_len);
        Some(out)
    }
}

#[cfg(not(unix))]
fn read_posix_shm(_name: &str, _width: u32, _height: u32) -> Option<Vec<u8>> {
    None
}
