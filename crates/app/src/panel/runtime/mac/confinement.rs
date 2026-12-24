use super::super::{cpu, pipe};
use super::{Result, Sandbox};
use crate::language::messages::extensions as says;
use std::{
    io,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_millis(40);
const MAX_RESIDENT: u64 = 64 * 1024 * 1024;
const PROFILE: &str = r#"(version 1)
(deny default)
; libignition opens the root itself. Rust reads the compatibility page size for its stack guard.
(allow file-read-data (literal "/"))
(allow sysctl-read (sysctl-name "hw.pagesize_compat"))
(allow process-exec (literal (param "PANEL")))
(allow file-read* file-map-executable
    (literal (param "PANEL"))
    (literal "/usr/lib/dyld")
    (literal "/usr/lib/libSystem.B.dylib")
    (literal "/usr/lib/libiconv.2.dylib"))
"#;

pub(super) fn prove(path: &Path) -> Result<()> {
    std::fs::File::open("/etc/hosts").map_err(|_| says::not_isolated())?;
    let deadline = Instant::now() + super::super::WITHIN;
    // The independent one-shot probe must exit successfully. It keeps
    // its original CPU cap and has no sampler racing its exit check.
    let mut probe = Sandbox(spawn(path, 5)?, None);
    pipe::nonblocking(&probe.0).map_err(|_| says::not_isolated())?;
    let reply = pipe::exchange(&mut probe.0, b"probe\n", deadline).map_err(|_| says::not_isolated())?;
    if reply != b"denied" {
        return Err(says::not_isolated());
    }
    while Instant::now() < deadline {
        if let Some(status) = probe.0.try_wait().map_err(|_| says::not_isolated())? {
            return status.success().then_some(()).ok_or_else(says::not_isolated);
        }
        thread::sleep(INTERVAL);
    }
    Err(says::not_isolated())
}

pub(super) fn guest(path: &Path) -> Result<Sandbox> {
    Sandbox::prepare(spawn(path, cpu::CEILING)?).map_err(|_| says::not_isolated())
}

fn spawn(path: &Path, cpu_seconds: u64) -> Result<std::process::Child> {
    cpu::require_waitable_children().map_err(|_| says::not_isolated())?;
    let executable = path.canonicalize().map_err(|_| says::not_isolated())?;
    let value = executable.to_str().ok_or_else(says::not_isolated)?;
    let mut command = Command::new("/usr/bin/sandbox-exec");
    command
        .arg("-D")
        .arg(format!("PANEL={value}"))
        .args(["-p", PROFILE])
        .arg(&executable)
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let limit = descriptor_ceiling()?;
    // SAFETY: detach uses scalar libc operations with no allocation or locks.
    unsafe { command.pre_exec(move || detach(limit, cpu_seconds)) };
    command.spawn().map_err(|_| says::not_isolated())
}

// A descriptor opened before a lowered soft limit can exceed OPEN_MAX.
pub(super) fn descriptor_ceiling() -> Result<i32> {
    let mut maximum = 0i32;
    let mut size = std::mem::size_of_val(&maximum);
    // SAFETY: the kernel writes at most size bytes to this local integer.
    let status = unsafe {
        libc::sysctlbyname(
            c"kern.maxfilesperproc".as_ptr(),
            std::ptr::addr_of_mut!(maximum).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if status != 0 || size != std::mem::size_of_val(&maximum) || maximum < 3 {
        return Err(says::not_isolated());
    }
    Ok(maximum)
}

fn detach(limit: i32, cpu_seconds: u64) -> io::Result<()> {
    isolate_session(limit)?;
    // SAFETY: valid limits, no borrowed state beyond the call.
    unsafe {
        for (resource, max) in [(libc::RLIMIT_CPU, cpu_seconds), (libc::RLIMIT_CORE, 0)] {
            let bounds = libc::rlimit { rlim_cur: max, rlim_max: max };
            if libc::setrlimit(resource, &bounds) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
    }
    Ok(())
}

pub(super) fn isolate_session(limit: i32) -> io::Result<()> {
    // SAFETY: scalar operations only between fork and exec. Keep the exec error pipe until exec succeeds.
    unsafe {
        if libc::setsid() < 0 {
            return Err(io::Error::last_os_error());
        }
        for fd in 3..limit {
            if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) < 0 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::EBADF) {
                    return Err(error);
                }
            }
        }
    }
    Ok(())
}

/// The worker owns the unreaped child until the watchdog has joined.
/// This keeps the PID reserved even if the guest exits between samples.
pub(in crate::panel::runtime) struct Monitor {
    stop: mpsc::Sender<()>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Monitor {
    pub fn start(child: &Sandbox, owner: std::os::unix::net::UnixStream) -> Result<Self> {
        let pid = child.0.id() as libc::pid_t;
        if !within_limit(pid) {
            return Err(says::not_isolated());
        }
        let (stop, rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("panel-memory".into())
            .spawn(move || {
                while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(INTERVAL) {
                    if !within_limit(pid) || super::supervisor::disconnected(&owner) {
                        // SAFETY: this exact child has not been reaped.
                        unsafe { libc::kill(pid, libc::SIGKILL) };
                        break;
                    }
                }
            })
            .map_err(|_| says::not_isolated())?;
        Ok(Self { stop, thread: Some(thread) })
    }

    pub fn stopped(&self) -> bool {
        self.thread.as_ref().is_none_or(thread::JoinHandle::is_finished)
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            eprintln!("yori-app: panel monitor failed");
        }
    }
}

fn within_limit(pid: libc::pid_t) -> bool {
    let mut task = std::mem::MaybeUninit::<libc::proc_taskinfo>::uninit();
    let size = std::mem::size_of_val(&task) as i32;
    // SAFETY: Darwin fills the exact task struct for PROC_PIDTASKINFO.
    // A short read or a failed query never permits continued execution.
    unsafe {
        libc::proc_pidinfo(pid, libc::PROC_PIDTASKINFO, 0, task.as_mut_ptr().cast(), size) == size
            && task.assume_init().pti_resident_size <= MAX_RESIDENT
    }
}
