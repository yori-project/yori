#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::{Waker, Watcher};

#[cfg(any(target_os = "linux", target_os = "macos"))]
use super::FOLDERS;
use super::{Loaded, SETTLE};
#[cfg(unix)]
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd, RawFd};
#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::sync::Arc;
#[cfg(unix)]
use std::sync::atomic::{AtomicBool, Ordering};

/// Why the thread woke.
pub enum Woke {
    /// Something in the folder changed (and has settled).
    Changed,
    /// The window asked for something, or the time given is up.
    Asked,
    /// The app is quitting.
    Stop,
}

/// Wakes the config thread from the window's (a byte down a pipe).
#[cfg(unix)]
#[derive(Clone)]
pub struct Waker {
    pipe: Arc<OwnedFd>,
    stop: Arc<AtomicBool>,
}

#[cfg(unix)]
impl Waker {
    /// Wake the thread to look at its requests.
    pub fn wake(&self) {
        // SAFETY: a valid fd of ours; one byte from a valid buffer. A
        // full pipe already holds a wake, so a failure loses nothing.
        let _ = unsafe { libc::write(self.pipe.as_raw_fd(), [1u8].as_ptr().cast(), 1) };
    }

    /// Stop the thread.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.wake();
    }
}

#[cfg(unix)]
fn pipe() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [0 as RawFd; 2];
    // SAFETY: `fds` has room for the two fds pipe(2) writes.
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: both fds are fresh and ours alone.
    let (r, w) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
    for fd in [&r, &w] {
        // SAFETY: valid fds; standard flags.
        unsafe {
            libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK);
            libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
        }
    }
    Ok((r, w))
}

/// Drain a non-blocking fd.
#[cfg(unix)]
fn drain(fd: RawFd) {
    let mut buf = [0u8; 4096];
    // SAFETY: a valid fd of ours; reading into a buffer of its size.
    while unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
}

/// Watches the config folder and its folders ([`FOLDERS`]).
#[cfg(unix)]
pub struct Watcher {
    wake_r: OwnedFd,
    waker: Waker,
    os: Os,
}

#[cfg(unix)]
impl Watcher {
    pub fn new(config: &Path) -> std::io::Result<Watcher> {
        let (wake_r, wake_w) = pipe()?;
        let waker = Waker { pipe: Arc::new(wake_w), stop: Arc::new(AtomicBool::new(false)) };
        let os = Os::new(config);
        Ok(Watcher { wake_r, waker, os })
    }

    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// Watch the files `loaded` came from too (where the OS needs each
    /// file watched, not only its folder).
    pub fn watch_files(&mut self, config: &Path, loaded: &Loaded) {
        self.os.watch_files(config, loaded);
    }

    /// Sleep until the folder changes or the window asks, or it is `until`.
    pub fn wait(&mut self, until: Option<std::time::Instant>) -> Woke {
        let mut changed: Option<std::time::Instant> = None;
        loop {
            if self.waker.stop.load(Ordering::SeqCst) {
                return Woke::Stop;
            }
            // Once something changed, only until things settle (or, if
            // they never do, a few settles' time).
            if changed.is_some_and(|at| at.elapsed() > 10 * SETTLE) {
                return Woke::Changed;
            }
            let left = until.map(|at| at.saturating_duration_since(std::time::Instant::now()));
            let timeout = changed.map(|_| SETTLE).or(left);
            match self.os.wait(self.wake_r.as_raw_fd(), timeout) {
                Event::Changed => {
                    changed.get_or_insert_with(std::time::Instant::now);
                }
                Event::Woken => {
                    drain(self.wake_r.as_raw_fd());
                    if self.waker.stop.load(Ordering::SeqCst) {
                        return Woke::Stop;
                    }
                    return if changed.is_some() { Woke::Changed } else { Woke::Asked };
                }
                Event::Quiet => return if changed.is_some() { Woke::Changed } else { Woke::Asked },
            }
        }
    }
}

#[cfg(unix)]
pub(super) enum Event {
    Changed,
    Woken,
    Quiet,
}

#[cfg(target_os = "linux")]
use linux::Os;
#[cfg(target_os = "macos")]
use macos::Os;
#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
use other::Os;

/// inotify on the folder and its folders: entries written, created,
/// moved and removed (an editor's save, or ours, is one of those).
#[cfg(target_os = "linux")]
mod linux {
    use super::{Event, FOLDERS, drain};
    use crate::config::layouts;
    use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd, RawFd};
    use std::path::Path;

    pub struct Os {
        fd: Option<OwnedFd>,
        watched: std::collections::HashSet<i32>,
    }

    // Content and names only: never attributes, which the thread's own
    // reads could change (access times), waking it again and again.
    const MASK: u32 = libc::IN_CLOSE_WRITE
        | libc::IN_MOVED_TO
        | libc::IN_MOVED_FROM
        | libc::IN_CREATE
        | libc::IN_DELETE
        | libc::IN_DELETE_SELF
        | libc::IN_MOVE_SELF;

    impl Os {
        pub fn new(config: &Path) -> Os {
            // SAFETY: plain flags; the fd is checked.
            let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
            // SAFETY: a fresh fd, ours alone.
            let fd = (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd) });
            let mut os = Os { fd, watched: Default::default() };
            os.add_all(config);
            os
        }

        fn add(&mut self, dir: &Path) {
            let (Some(fd), Ok(path)) = (&self.fd, std::ffi::CString::new(dir.as_os_str().as_encoded_bytes())) else {
                return;
            };
            // SAFETY: a valid fd and NUL-terminated path; a path watched
            // already, or missing, is fine (the call fails or reuses it).
            let watch = unsafe { libc::inotify_add_watch(fd.as_raw_fd(), path.as_ptr(), MASK) };
            if watch >= 0 {
                self.watched.insert(watch);
            }
        }

        fn add_all(&mut self, config: &Path) {
            self.add(config);
            for folder in FOLDERS {
                self.add(&config.join(folder));
            }
        }

        pub fn watch_files(&mut self, config: &Path, loaded: &super::Loaded) {
            let old = std::mem::take(&mut self.watched);
            self.add_all(config);
            layouts::folders(config, &loaded.layouts).iter().for_each(|folder| self.add(folder));
            crate::config::layout_files::watch(config, &loaded.layouts, |file| {
                self.add(Path::new(&format!("/proc/self/fd/{}", file.as_raw_fd())));
            });
            if let Some(fd) = &self.fd {
                for &id in old.difference(&self.watched) {
                    // SAFETY: our own watch. A removed folder may have lost it already.
                    unsafe { libc::inotify_rm_watch(fd.as_raw_fd(), id) };
                }
            }
        }

        pub fn wait(&mut self, wake: RawFd, timeout: Option<std::time::Duration>) -> Event {
            let inotify = self.fd.as_ref().map_or(-1, |f| f.as_raw_fd());
            let mut fds = [
                libc::pollfd { fd: wake, events: libc::POLLIN, revents: 0 },
                libc::pollfd { fd: inotify, events: libc::POLLIN, revents: 0 },
            ];
            let ms = timeout.map_or(-1, |t| t.as_millis().min(i32::MAX as u128) as i32);
            // SAFETY: two valid pollfds (a negative fd is ignored by poll).
            let n = unsafe { libc::poll(fds.as_mut_ptr(), 2, ms) };
            if n <= 0 {
                return Event::Quiet;
            }
            if fds[0].revents != 0 {
                return Event::Woken;
            }
            drain(inotify);
            Event::Changed
        }
    }
}

/// kqueue on the folder, its folders and each file in them: a folder says
/// when its entries change (an editor's or our save, renaming over),
/// a file when it's written in place.
#[cfg(target_os = "macos")]
mod macos {
    use super::{Event, FOLDERS, Loaded};
    use crate::model::layouts::FILE;
    use crate::model::quick_actions::icon_file;
    use std::os::fd::{AsRawFd, FromRawFd as _, OwnedFd, RawFd};
    use std::path::{Path, PathBuf};

    pub struct Os {
        kq: Option<OwnedFd>,
        watched: Vec<OwnedFd>,
        wake: Option<RawFd>,
    }

    impl Os {
        pub fn new(config: &Path) -> Os {
            // SAFETY: no arguments; the fd is checked.
            let kq = unsafe { libc::kqueue() };
            // SAFETY: a fresh fd, ours alone.
            let kq = (kq >= 0).then(|| unsafe { OwnedFd::from_raw_fd(kq) });
            let mut os = Os { kq, watched: Vec::new(), wake: None };
            os.rewatch(&folders(config));
            os
        }

        fn rewatch(&mut self, paths: &[PathBuf]) {
            self.watched.clear();
            let Some(kq) = self.kq.as_ref().map(AsRawFd::as_raw_fd) else { return };
            for path in paths {
                let Ok(c) = std::ffi::CString::new(path.as_os_str().as_encoded_bytes().to_vec()) else { continue };
                // SAFETY: a NUL-terminated path; O_EVTONLY opens for events only.
                let fd = unsafe { libc::open(c.as_ptr(), libc::O_EVTONLY | libc::O_CLOEXEC | libc::O_NONBLOCK) };
                if fd < 0 {
                    continue;
                }
                // SAFETY: a fresh fd, ours alone.
                let fd = unsafe { OwnedFd::from_raw_fd(fd) };
                self.observe(fd, kq);
            }
        }

        fn observe(&mut self, fd: OwnedFd, kq: RawFd) {
            let change = libc::kevent {
                ident: fd.as_raw_fd() as usize,
                filter: libc::EVFILT_VNODE,
                flags: libc::EV_ADD | libc::EV_CLEAR,
                // Content and names only, never attributes (as on Linux).
                fflags: libc::NOTE_WRITE | libc::NOTE_EXTEND | libc::NOTE_DELETE | libc::NOTE_RENAME,
                data: 0,
                udata: std::ptr::null_mut(),
            };
            // SAFETY: a valid kqueue and one change; no events asked for.
            unsafe { libc::kevent(kq, &change, 1, std::ptr::null_mut(), 0, std::ptr::null()) };
            self.watched.push(fd);
        }

        pub fn watch_files(&mut self, config: &Path, loaded: &Loaded) {
            let mut paths = folders(config);
            paths.extend(
                ["settings.toml", "keys.toml", crate::model::snippets::FILE, crate::model::quick_actions::FILE]
                    .map(|file| config.join(file)),
            );
            let icons = crate::config::action_icons::files(config);
            paths.extend(icons.into_iter().map(|name| config.join(icon_file::FOLDER).join(name)));
            paths.extend(loaded.themes.iter().map(|t| config.join("themes").join(format!("{}.toml", t.id))));
            paths.extend(loaded.language_files.iter().map(|file| file.path.clone()));
            let in_use = crate::config::layouts::folders(config, &loaded.layouts);
            paths.extend(in_use.into_iter().flat_map(|folder| [folder.join(FILE), folder]));
            self.rewatch(&paths);
            if let Some(kq) = self.kq.as_ref().map(AsRawFd::as_raw_fd) {
                crate::config::layout_files::watch(config, &loaded.layouts, |file| self.observe(file.into(), kq));
            }
        }

        pub fn wait(&mut self, wake: RawFd, timeout: Option<std::time::Duration>) -> Event {
            let Some(kq) = &self.kq else {
                return wait_pipe(wake, timeout);
            };
            if self.wake != Some(wake) {
                let change = libc::kevent {
                    ident: wake as usize,
                    filter: libc::EVFILT_READ,
                    flags: libc::EV_ADD,
                    fflags: 0,
                    data: 0,
                    udata: std::ptr::null_mut(),
                };
                // SAFETY: a valid kqueue and one change.
                unsafe { libc::kevent(kq.as_raw_fd(), &change, 1, std::ptr::null_mut(), 0, std::ptr::null()) };
                self.wake = Some(wake);
            }
            let ts = timeout.map(|t| libc::timespec {
                tv_sec: t.as_secs() as libc::time_t,
                tv_nsec: libc::c_long::from(t.subsec_nanos() as i32),
            });
            // SAFETY: an all-zero kevent is a valid value to be overwritten.
            let mut events: [libc::kevent; 8] = unsafe { std::mem::zeroed() };
            let n = unsafe {
                // SAFETY: a valid kqueue, room for 8 events, and a timeout or none.
                libc::kevent(
                    kq.as_raw_fd(),
                    std::ptr::null(),
                    0,
                    events.as_mut_ptr(),
                    events.len() as i32,
                    ts.as_ref().map_or(std::ptr::null(), |t| t as *const _),
                )
            };
            if n <= 0 {
                return Event::Quiet;
            }
            if events[..n as usize].iter().any(|e| e.ident == wake as usize) {
                return Event::Woken;
            }
            Event::Changed
        }
    }

    fn folders(config: &Path) -> Vec<PathBuf> {
        std::iter::once(config.to_path_buf()).chain(FOLDERS.map(|folder| config.join(folder))).collect()
    }

    fn wait_pipe(wake: RawFd, timeout: Option<std::time::Duration>) -> Event {
        let mut fds = [libc::pollfd { fd: wake, events: libc::POLLIN, revents: 0 }];
        let ms = timeout.map_or(-1, |t| t.as_millis().min(i32::MAX as u128) as i32);
        // SAFETY: one valid pollfd.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), 1, ms) };
        if n > 0 { Event::Woken } else { Event::Quiet }
    }
}

/// Elsewhere on Unix: no notifications; the window's focus reads it again.
#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
mod other {
    use super::Event;
    use std::os::fd::RawFd;
    use std::path::Path;

    pub struct Os;

    impl Os {
        pub fn new(_: &Path) -> Os {
            Os
        }

        pub fn watch_files(&mut self, _: &Path, _: &super::Loaded) {}

        pub fn wait(&mut self, wake: RawFd, timeout: Option<std::time::Duration>) -> Event {
            let mut fds = [libc::pollfd { fd: wake, events: libc::POLLIN, revents: 0 }];
            let ms = timeout.map_or(-1, |t| t.as_millis().min(i32::MAX as u128) as i32);
            // SAFETY: one valid pollfd.
            let n = unsafe { libc::poll(fds.as_mut_ptr(), 1, ms) };
            if n > 0 { Event::Woken } else { Event::Quiet }
        }
    }
}
