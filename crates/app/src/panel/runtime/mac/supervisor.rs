//! Each helper owns one sandbox. The desktop can request turns, check liveness or disconnect.
mod channel;
use super::{Result, confinement};
use crate::language::messages::extensions as says;
use crate::panel::runtime::{REAP_WINDOW, WITHIN, cpu, reap};
use channel::Channel;
pub(super) use channel::disconnected;
use std::{
    env, io,
    net::Shutdown,
    os::{
        fd::OwnedFd,
        unix::{ffi::OsStrExt, net::UnixStream, process::CommandExt},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const ROLE: &str = "--panel-supervisor";
const READY: &[u8] = b"ready";
// The app sends only newline-terminated JSON to a guest.
const CHECK: &[u8] = b"check";
const IDLE_CHECK: Duration = Duration::from_millis(40);

pub(in crate::panel::runtime) struct Supervisor {
    process: Option<Child>,
    channel: Channel,
}

impl Supervisor {
    #[cfg(all(test, feature = "harness"))]
    pub(super) fn socket(&mut self) -> &mut UnixStream {
        &mut self.channel.0
    }

    #[cfg(all(test, feature = "harness"))]
    pub(super) fn process(&mut self) -> &mut Child {
        self.process.as_mut().unwrap()
    }

    pub(super) fn launch(path: &Path) -> Result<Self> {
        Self::start(path).map_err(|_| says::not_isolated())
    }

    fn start(path: &Path) -> io::Result<Self> {
        cpu::require_waitable_children()?;
        let path = path.canonicalize()?;
        let (host, socket) = UnixStream::pair()?;
        let channel = Channel::new(host)?;
        let mut command = Self::command(socket)?;
        let deadline = Instant::now() + WITHIN;
        let mut supervisor = Self { process: Some(command.spawn()?), channel };
        drop(command);
        if supervisor.exchange(path.as_os_str().as_bytes(), deadline)? != READY {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(supervisor)
    }

    fn command(socket: UnixStream) -> io::Result<Command> {
        let mut command = Command::new(env::current_exe()?.canonicalize()?);
        command
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::from(OwnedFd::from(socket)))
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(not(test))]
        command.arg(ROLE);
        #[cfg(test)]
        command.env("YORI_TEST_SUPERVISOR", "1").args([
            "--exact",
            "panel::runtime::mac::supervisor::helper",
            "--ignored",
            "--test-threads=1",
        ]);
        let limit = confinement::descriptor_ceiling().map_err(|_| io::Error::from(io::ErrorKind::PermissionDenied))?;
        // SAFETY: only setsid and fcntl scalar operations before exec.
        unsafe { command.pre_exec(move || confinement::isolate_session(limit)) };
        Ok(command)
    }

    pub(in crate::panel::runtime) fn stopped(&self) -> bool {
        !self.channel.quiet()
    }

    pub(in crate::panel::runtime) fn check_running(&mut self) -> Result<()> {
        let reply = self.exchange(CHECK, Instant::now() + REAP_WINDOW).map_err(|_| says::stopped())?;
        (reply == READY).then_some(()).ok_or_else(says::stopped)
    }

    pub(in crate::panel::runtime) fn exchange(&mut self, bytes: &[u8], deadline: Instant) -> io::Result<Vec<u8>> {
        self.channel.send(bytes, deadline)?;
        self.channel.receive(deadline)
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        // The helper must stay alive until it has reaped its own child.
        let _ = self.channel.0.shutdown(Shutdown::Both);
        let Some(mut child) = self.process.take() else { return };
        if let Err(error) = reap(&mut child, Instant::now() + REAP_WINDOW * 2) {
            eprintln!("yori-app: delayed panel supervisor cleanup: {error}");
            wait_for_exit(child);
        }
    }
}

fn wait_for_exit(mut child: Child) {
    let waiter = std::thread::Builder::new().name("panel-reap".into()).spawn(move || {
        if let Err(error) = child.wait() {
            eprintln!("yori-app: cannot reap panel supervisor: {error}");
        }
    });
    if let Err(error) = waiter {
        eprintln!("yori-app: cannot start panel waiter: {error}");
    }
}

pub(crate) fn entry() -> Option<i32> {
    if env::args_os().nth(1)?.as_os_str() != ROLE {
        return None;
    }
    Some(i32::from(!crate::panel::SUPPORTED || run().is_err()))
}

fn run() -> io::Result<()> {
    let deadline = Instant::now() + WITHIN;
    require_app_parent()?;
    let mut channel = Channel::from_owner()?;
    let mut guest = start_guest(&mut channel, deadline)?;
    let monitor = confinement::Monitor::start(&guest, channel.0.try_clone()?)
        .map_err(|_| io::Error::from(io::ErrorKind::PermissionDenied))?;
    confirm(&mut channel, &guest, deadline)?;
    supervise(&mut channel, &mut guest, &monitor)
}

fn supervise(channel: &mut Channel, guest: &mut super::Sandbox, monitor: &confinement::Monitor) -> io::Result<()> {
    while !monitor.stopped() && guest.check_running().is_ok() {
        if channel.pending(Instant::now() + IDLE_CHECK)? {
            relay(channel, guest)?;
        }
    }
    Ok(())
}

fn confirm(channel: &mut Channel, guest: &super::Sandbox, deadline: Instant) -> io::Result<()> {
    guest.check_running().map_err(|_| io::Error::from(io::ErrorKind::PermissionDenied))?;
    channel.send(READY, deadline)
}

fn start_guest(channel: &mut Channel, deadline: Instant) -> io::Result<super::Sandbox> {
    let name = channel.receive(deadline)?;
    let path = Path::new(std::ffi::OsStr::from_bytes(&name));
    if !path.is_absolute() || !path.is_file() || path.canonicalize()? != path {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    confinement::guest(path).map_err(|_| io::Error::from(io::ErrorKind::PermissionDenied))
}

fn relay(channel: &mut Channel, guest: &mut super::Sandbox) -> io::Result<()> {
    let deadline = Instant::now() + WITHIN;
    let request = channel.receive(deadline)?;
    if request == CHECK {
        return confirm(channel, guest, deadline);
    }
    let reply = guest.exchange(&request, deadline)?;
    channel.send(&reply, deadline)
}

fn require_app_parent() -> io::Result<()> {
    let mut path = [0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the OS receives the size of this stack buffer and the current parent identifier.
    let n = unsafe { libc::proc_pidpath(libc::getppid(), path.as_mut_ptr().cast(), path.len() as u32) };
    if n <= 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let parent = PathBuf::from(std::ffi::OsStr::from_bytes(&path[..n as usize]));
    if parent.canonicalize()? != env::current_exe()?.canonicalize()? {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

#[test]
#[ignore = "private subprocess entry point for the native tests"]
fn helper() {
    if env::var_os("YORI_TEST_SUPERVISOR").is_some() {
        let _ = run();
    }
}
