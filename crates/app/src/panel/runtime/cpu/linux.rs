//! The Linux process clock uses a numeric ID. Never accept a sample
//! across exit of the pidfd-pinned guest or use that ID to signal it.
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::time::Duration;

pub(in crate::panel::runtime) struct Process {
    pidfd: File,
    clock: libc::clockid_t,
}

impl Process {
    pub(in crate::panel::runtime) fn new(pidfd: &File, pid: libc::pid_t) -> io::Result<Self> {
        let mut clock = 0;
        // SAFETY: valid output address, no ownership transfer.
        let error = unsafe { libc::clock_getcpuclockid(pid, &mut clock) };
        if error != 0 {
            return Err(io::Error::from_raw_os_error(error));
        }
        Ok(Self { pidfd: pidfd.try_clone()?, clock })
    }

    fn alive(&self) -> io::Result<()> {
        let mut fd = libc::pollfd { fd: self.pidfd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: one borrowed, initialized pollfd. Exit makes the pidfd readable.
        match unsafe { libc::poll(&mut fd, 1, 0) } {
            0 => Ok(()),
            -1 => Err(io::Error::last_os_error()),
            _ => Err(io::ErrorKind::BrokenPipe.into()),
        }
    }

    pub(super) fn cpu(&self) -> io::Result<Duration> {
        self.alive()?;
        let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: a kernel clock ID and a writable timespec.
        if unsafe { libc::clock_gettime(self.clock, &mut time) } != 0 {
            return Err(io::Error::last_os_error());
        }
        self.alive()?;
        if time.tv_sec < 0 || !(0..1_000_000_000).contains(&time.tv_nsec) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Duration::new(time.tv_sec as u64, time.tv_nsec as u32))
    }

    pub(super) fn kill(&self) -> io::Result<()> {
        super::super::launch::signal(&self.pidfd, libc::SIGKILL)
    }
}
