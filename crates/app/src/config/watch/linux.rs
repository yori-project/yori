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
        crate::config::layout_files::watch_assets(&loaded.layouts, |file| {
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
