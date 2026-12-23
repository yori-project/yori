//! The system clipboard: ⌘C and programs' clipboard writes
//! put text on it, ⌘V reads it. One backend per platform, here and
//! nowhere else (engineering standards: one module per concern).
//!
//! Reading can wait on another program (whoever owns the clipboard), so
//! [`Clipboard::read`] runs on a thread of its own and hands the text to
//! `done`; the window never waits for it, and nothing it shares with the
//! window is held while it waits. Every read is bounded in time (a few
//! seconds, then it gives up and says so) and in size ([`MAX_PASTE`]).
//! Writing never blocks: each backend serves the text from a thread of its
//! own.
//!
//! On Linux the backend follows the display the window is on: Wayland
//! when `WAYLAND_DISPLAY` is set (winit's choice too), else X11.

use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use std::sync::Arc;
use std::time::Duration;

/// The most text one paste may carry: a clipboard holding more is
/// refused with a message, never pasted in part.
pub const MAX_PASTE: usize = 16 << 20;

/// The longest a read may take before it's given up.
pub const READ_TIMEOUT: Duration = Duration::from_secs(3);

/// What a read that hit [`MAX_PASTE`] says.
fn too_big() -> Said {
    refusals::clipboard_too_big(Theirs::number(MAX_PASTE >> 20)).into()
}

/// What is said when the system has no clipboard to reach, as `why` has it.
#[cfg(not(any(target_os = "macos", windows)))]
fn no_clipboard(why: impl std::fmt::Display) -> Said {
    refusals::no_clipboard(Theirs::error(why)).into()
}

/// The clipboard, once reached.
pub struct Clipboard {
    backend: Arc<Backend>,
    /// Reads take turns (an X11 read waits on one connection's events);
    /// writes never wait for it, so the window never waits on a read.
    reads: Arc<std::sync::Mutex<()>>,
}

impl Clipboard {
    /// The clipboard of the display the window is on. The error says why
    /// there's none (copy and paste then say so).
    pub fn open() -> Result<Clipboard, Said> {
        Ok(Clipboard { backend: Arc::new(Backend::open()?), reads: Arc::default() })
    }

    /// Put `text` on the clipboard.
    pub fn write(&self, text: &str) -> Result<(), Said> {
        self.backend.write(text)
    }

    /// Read the clipboard's text on a thread of its own, then call `done`
    /// with it (or why it couldn't).
    pub fn read(&self, done: impl FnOnce(Result<String, Said>) + Send + 'static) -> Result<(), Said> {
        let (backend, reads) = (self.backend.clone(), self.reads.clone());
        let spawned = std::thread::Builder::new().name("yori-app-paste".into()).spawn(move || {
            let text = {
                let _turn = reads.lock().unwrap();
                backend.read()
            };
            done(text);
        });
        spawned.map(|_| ()).map_err(|e| refusals::pasting(Theirs::error(e)).into())
    }
}

/// Read `pipe` to its end, giving up after `timeout` (a writer that never
/// finishes) or past `limit` bytes.
#[cfg(unix)]
pub fn read_bounded(
    mut pipe: impl std::io::Read + std::os::fd::AsRawFd,
    limit: usize,
    timeout: Duration,
) -> Result<Vec<u8>, Said> {
    let deadline = std::time::Instant::now() + timeout;
    let mut bytes = Vec::new();
    let mut buf = vec![0u8; 64 << 10];
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Err(refusals::clipboard_slow().into());
        }
        let mut fd = libc::pollfd { fd: pipe.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let ms = i32::try_from(left.as_millis().max(1)).unwrap_or(i32::MAX);
        // SAFETY: one valid pollfd, for the call only.
        let ready = unsafe { libc::poll(&mut fd, 1, ms) };
        if ready < 0 {
            let e = std::io::Error::last_os_error();
            if e.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(refusals::pasting(Theirs::error(e)).into());
        }
        if ready == 0 {
            continue;
        }
        match pipe.read(&mut buf) {
            Ok(0) => return Ok(bytes),
            Ok(n) => {
                if bytes.len() + n > limit {
                    return Err(too_big());
                }
                bytes.extend_from_slice(&buf[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(refusals::pasting(Theirs::error(e)).into()),
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
enum Backend {
    X11(Box<x11_clipboard::Clipboard>),
    Wayland,
}

#[cfg(all(unix, not(target_os = "macos")))]
impl Backend {
    fn open() -> Result<Backend, Said> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|d| !d.is_empty()) {
            // Reaching the compositor's data-control protocol now, so a
            // missing one is said at once, not on the first copy.
            return match wl_clipboard_rs::utils::is_primary_selection_supported() {
                Ok(_) => Ok(Backend::Wayland),
                // A compositor without it may still run XWayland, whose X11
                // clipboard it shares with Wayland programs.
                Err(e) => match std::env::var_os("DISPLAY").filter(|d| !d.is_empty()) {
                    Some(_) => x11_clipboard::Clipboard::new()
                        .map(|c| Backend::X11(Box::new(c)))
                        .map_err(|x| no_clipboard(format!("Wayland: {e}; X11: {x}"))),
                    None => Err(no_clipboard(format!("Wayland: {e}"))),
                },
            };
        }
        x11_clipboard::Clipboard::new()
            .map(|c| Backend::X11(Box::new(c)))
            .map_err(|e| no_clipboard(format!("X11: {e}")))
    }

    fn write(&self, text: &str) -> Result<(), Said> {
        match self {
            Backend::X11(c) => {
                let atoms = &c.setter.atoms;
                c.store(atoms.clipboard, atoms.utf8_string, text.as_bytes())
                    .map_err(|e| refusals::copying(Theirs::error(e)).into())
            }
            Backend::Wayland => {
                use wl_clipboard_rs::copy::{MimeType, Options, Source};
                // Served from a thread of wl-clipboard-rs's own until
                // something else takes the clipboard.
                let source = Source::Bytes(text.as_bytes().to_vec().into_boxed_slice());
                Options::new().copy(source, MimeType::Text).map_err(|e| refusals::copying(Theirs::error(e)).into())
            }
        }
    }

    fn read(&self) -> Result<String, Said> {
        let bytes = match self {
            Backend::X11(c) => {
                // The X11 transfer has its own time limit; its size is
                // checked once it's in.
                let atoms = &c.getter.atoms;
                let bytes = c
                    .load(atoms.clipboard, atoms.utf8_string, atoms.property, READ_TIMEOUT)
                    .map_err(|e| refusals::pasting(Theirs::error(e)))?;
                if bytes.len() > MAX_PASTE {
                    return Err(too_big());
                }
                bytes
            }
            Backend::Wayland => {
                use wl_clipboard_rs::paste::{ClipboardType, Error, MimeType, Seat, get_contents};
                match get_contents(ClipboardType::Regular, Seat::Unspecified, MimeType::Text) {
                    Ok((pipe, _)) => read_bounded(pipe, MAX_PASTE, READ_TIMEOUT)?,
                    Err(Error::ClipboardEmpty | Error::NoMimeType) => Vec::new(),
                    Err(e) => return Err(refusals::pasting(Theirs::error(e)).into()),
                }
            }
        };
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

#[cfg(target_os = "macos")]
struct Backend;

#[cfg(target_os = "macos")]
impl Backend {
    fn open() -> Result<Backend, Said> {
        Ok(Backend)
    }

    fn pasteboard() -> objc2::rc::Retained<objc2_app_kit::NSPasteboard> {
        objc2_app_kit::NSPasteboard::generalPasteboard()
    }

    fn write(&self, text: &str) -> Result<(), Said> {
        use objc2_foundation::NSString;
        let pasteboard = Self::pasteboard();
        pasteboard.clearContents();
        // SAFETY: NSPasteboardTypeString is a constant AppKit provides.
        let kind = unsafe { objc2_app_kit::NSPasteboardTypeString };
        if pasteboard.setString_forType(&NSString::from_str(text), kind) {
            Ok(())
        } else {
            Err(refusals::clipboard_refused().into())
        }
    }

    fn read(&self) -> Result<String, Said> {
        // SAFETY: as in `write`.
        let kind = unsafe { objc2_app_kit::NSPasteboardTypeString };
        let text = Self::pasteboard().stringForType(kind).map(|s| s.to_string()).unwrap_or_default();
        if text.len() > MAX_PASTE {
            return Err(too_big());
        }
        Ok(text)
    }
}

#[cfg(windows)]
mod win;
#[cfg(windows)]
use win::Backend;

#[cfg(not(any(unix, windows)))]
struct Backend;

#[cfg(not(any(unix, windows)))]
impl Backend {
    fn open() -> Result<Backend, Said> {
        Err(no_clipboard(std::env::consts::OS))
    }

    fn write(&self, _text: &str) -> Result<(), Said> {
        Err(no_clipboard(std::env::consts::OS))
    }

    fn read(&self) -> Result<String, Said> {
        Err(no_clipboard(std::env::consts::OS))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::fd::FromRawFd as _;

    /// A pipe's two ends, as files.
    fn pipe() -> (std::fs::File, std::fs::File) {
        let mut fds = [0; 2];
        // SAFETY: a valid array for pipe(2) to fill.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        // SAFETY: two fresh fds, each owned by one file from here on.
        unsafe { (std::fs::File::from_raw_fd(fds[0]), std::fs::File::from_raw_fd(fds[1])) }
    }

    #[test]
    fn a_writer_that_never_writes_is_given_up_on() {
        let (read, _write) = pipe();
        let started = std::time::Instant::now();
        let r = read_bounded(read, 1024, Duration::from_millis(200));
        assert!(r.as_ref().is_err_and(|e| e.in_english().contains("took too long to answer")), "{r:?}");
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn a_read_ends_with_its_writer_and_refuses_too_much() {
        use std::io::Write as _;
        let (read, mut write) = pipe();
        write.write_all(b"hello").unwrap();
        drop(write);
        assert_eq!(read_bounded(read, 1024, Duration::from_secs(1)).unwrap(), b"hello");
        let (read, mut write) = pipe();
        write.write_all(&[b'x'; 100]).unwrap();
        drop(write);
        let r = read_bounded(read, 10, Duration::from_secs(1));
        assert!(r.as_ref().is_err_and(|e| e.in_english().contains("nothing was pasted")), "{r:?}");
    }
}
