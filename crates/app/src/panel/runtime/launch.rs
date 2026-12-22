//! Only the system sandbox receives the prepared files. Neither a path in
//! the checkout nor a caller's descriptor table is visible to the executable.
use super::{Sandbox, WITHIN, cpu, filter, pipe};
use std::fs::File;
use std::io::Read;
use std::io::{self, Seek, Write};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

const ADDRESS_SPACE: u64 = 64 * 1024 * 1024;

pub(super) fn launch(bytes: &[u8], launcher: &str) -> io::Result<Sandbox> {
    let deadline = Instant::now() + WITHIN;
    let executable = sealed(bytes)?;
    let policy = sealed(&filter::policy())?;
    let (input, output) = io::pipe()?;
    let (status, report) = io::pipe()?;
    pipe::set_nonblocking(&output)?;
    let mut child = spawn(launcher, [input.as_raw_fd(), policy.as_raw_fd(), report.as_raw_fd()])?;
    drop((input, report));
    // A failed handshake leaves an empty, non-executable /panel.
    let (guest, pid) = match identify(status, child.id(), deadline) {
        Ok(guest) => guest,
        Err(error) => {
            drop(output);
            super::terminate(&mut child);
            return Err(error);
        }
    };
    let mut sandbox = Sandbox(child, None, guest);
    sandbox.1 = Some(cpu::Guard::start(cpu::Process::new(&sandbox.2, pid)?)?);
    pipe::nonblocking(&sandbox.0)?;
    deliver(executable, output, deadline)?;
    Ok(sandbox)
}

fn deliver(mut executable: File, mut output: io::PipeWriter, deadline: Instant) -> io::Result<()> {
    let mut buffer = [0; 4096];
    loop {
        let n = executable.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        pipe::ready(&output, libc::POLLOUT, deadline)?;
        output.write_all(&buffer[..n])?;
    }
    Ok(())
}
fn spawn(launcher: &str, descriptors: [RawFd; 3]) -> io::Result<Child> {
    cpu::require_waitable_children()?;
    let mut command = Command::new(launcher);
    command
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .args([
            "--unshare-user",
            "--unshare-pid",
            // No guest subprocess is allowed. An extra PID 1 reaper would
            // require granting wait4 to every panel.
            "--as-pid-1",
            "--unshare-ipc",
            "--unshare-uts",
            "--unshare-net",
            "--disable-userns",
            "--assert-userns-disabled",
            "--new-session",
            "--die-with-parent",
            "--clearenv",
            "--cap-drop",
            "ALL",
            "--hostname",
            "panel",
            "--chdir",
            "/",
            "--perms",
            "0500",
            "--ro-bind-data",
        ])
        .arg(descriptors[0].to_string())
        .args(["/panel", "--remount-ro", "/", "--seccomp"])
        .arg(descriptors[1].to_string())
        .arg("--info-fd")
        .arg(descriptors[2].to_string())
        .args(["--", "/panel"]);
    // SAFETY: only async-signal-safe syscalls and errno checks in the child.
    // The owned descriptors live through spawn and bwrap consumes them.
    unsafe { command.pre_exec(move || restrict(descriptors)) };
    command.spawn()
}

fn sealed(bytes: &[u8]) -> io::Result<File> {
    // SAFETY: constant terminated name. On success the caller owns the fd.
    let fd = unsafe { libc::memfd_create(c"panel".as_ptr(), libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: checked new descriptor, transferred once.
    let mut file = unsafe { File::from_raw_fd(fd) };
    if fd < 3 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    file.write_all(bytes)?;
    file.rewind()?;
    let seals = libc::F_SEAL_WRITE | libc::F_SEAL_GROW | libc::F_SEAL_SHRINK | libc::F_SEAL_SEAL;
    // SAFETY: fd belongs to file and the command takes a bitmask.
    check(unsafe { libc::fcntl(fd, libc::F_ADD_SEALS, seals) })?;
    Ok(file)
}

fn restrict(descriptors: [RawFd; 3]) -> io::Result<()> {
    // SAFETY: scalar arguments only. CLOEXEC preserves the spawn error pipe
    // until exec, but passes nothing extra to the launched process.
    unsafe {
        check(libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0))?;
        check(libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, libc::CLOSE_RANGE_CLOEXEC) as i32)?;
        for fd in descriptors {
            check(libc::fcntl(fd, libc::F_SETFD, 0))?;
        }
        for (resource, cap) in
            [(libc::RLIMIT_AS, ADDRESS_SPACE), (libc::RLIMIT_CPU, cpu::CEILING), (libc::RLIMIT_CORE, 0)]
        {
            check(libc::setrlimit(resource, &libc::rlimit { rlim_cur: cap, rlim_max: cap }))?;
        }
    }
    Ok(())
}

fn check(result: i32) -> io::Result<()> {
    if result < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

#[derive(serde::Deserialize)]
struct Status {
    #[serde(rename = "child-pid")]
    pid: libc::pid_t,
}

fn identify(mut status: io::PipeReader, wrapper: u32, deadline: Instant) -> io::Result<(File, libc::pid_t)> {
    let mut bytes = [0; 4096];
    let mut used = 0;
    loop {
        pipe::ready(&status, libc::POLLIN, deadline)?;
        let n = status.read(&mut bytes[used..])?;
        if n == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        used += n;
        match serde_json::from_slice::<Status>(&bytes[..used]) {
            Ok(value) => return Ok((pin(value.pid, wrapper)?, value.pid)),
            Err(e) if e.is_eof() && used < bytes.len() => continue,
            Err(_) => return Err(io::ErrorKind::InvalidData.into()),
        }
    }
}

fn pin(pid: libc::pid_t, wrapper: u32) -> io::Result<File> {
    // SAFETY: only scalar arguments. A successful syscall returns a new owned fd.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) as i32 };
    check(fd)?;
    // SAFETY: pidfd_open transferred ownership above.
    let guest = unsafe { File::from_raw_fd(fd) };
    let children = std::fs::read_to_string(format!("/proc/{wrapper}/task/{wrapper}/children"))?;
    if children.trim().parse::<libc::pid_t>() != Ok(pid) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    signal(&guest, 0)?;
    Ok(guest)
}
pub(super) fn signal(guest: &File, signal: i32) -> io::Result<()> {
    // SAFETY: a live pidfd and null siginfo request kernel-generated signal metadata.
    check(unsafe {
        libc::syscall(libc::SYS_pidfd_send_signal, guest.as_raw_fd(), signal, std::ptr::null::<libc::siginfo_t>(), 0)
            as i32
    })
}

pub(super) fn stop(guest: &File, wrapper: &mut Child) {
    if let Err(error) = signal(guest, libc::SIGKILL)
        && error.raw_os_error() != Some(libc::ESRCH)
    {
        eprintln!("yori-app: cannot stop panel guest: {error}");
    }
    let deadline = Instant::now() + super::REAP_WINDOW;
    if let Err(error) = pipe::ready(guest, libc::POLLIN, deadline) {
        eprintln!("yori-app: panel guest exit unconfirmed: {error}");
    }
    if super::reap(wrapper, deadline).is_err() {
        super::terminate(wrapper);
    }
}

#[test]
fn unavailable_or_unrelated_guest_is_refused_before_sending_bytes() {
    assert!(pin(-1, std::process::id()).is_err());
    assert!(pin(std::process::id() as _, std::process::id()).is_err());
    let (read, mut write) = io::pipe().unwrap();
    write.write_all(b"bad").unwrap();
    assert!(identify(read, std::process::id(), Instant::now() + WITHIN).is_err());
}

#[test]
fn stopped_launcher_cannot_hold_the_worker() {
    use std::{sync::mpsc, time::Duration};
    let sandbox = launch(super::tests::PROBE, super::BWRAP).unwrap();
    let pid = sandbox.0.id() as libc::pid_t;
    // SAFETY: our own unreaped wrapper. Success yields an owned descriptor.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) as i32 };
    assert!(fd >= 0);
    // SAFETY: verified above.
    let launcher = unsafe { File::from_raw_fd(fd) };
    let guest = sandbox.2.try_clone().unwrap();
    signal(&launcher, libc::SIGSTOP).unwrap();
    let (tx, rx) = mpsc::channel();
    let closer = std::thread::spawn(move || {
        drop(sandbox);
        tx.send(()).unwrap();
    });
    let result = rx.recv_timeout(Duration::from_secs(1));
    if result.is_err() {
        let _ = signal(&launcher, libc::SIGCONT);
    }
    closer.join().unwrap();
    result.unwrap();
    pipe::ready(&guest, libc::POLLIN, Instant::now() + Duration::from_millis(100)).unwrap();
    pipe::ready(&launcher, libc::POLLIN, Instant::now() + Duration::from_millis(100)).unwrap();
    // SAFETY: query only this test's child.
    assert_eq!(unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) }, -1);
    assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::ECHILD));
}
