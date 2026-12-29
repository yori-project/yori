//! Process discovery, instance/VM locking, detached helper spawning, and
//! host project archive packaging for macOS `yori-vm`.

use crate::config::SandboxPaths;
use crate::image::create_private_dir;
use crate::protocol::{ControlRequest, send_request};
use crate::provider::SandboxError;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

/// Override path to the `yori-vm` helper binary (for development and tests).
pub const YORI_VM_BIN_ENV: &str = "YORI_VM_BIN";

/// Exclusive `flock` guard held across start/stop/reset to prevent concurrent
/// supervisor launches or socket races.
pub(crate) struct InstanceLock {
    _file: fs::File,
}

pub(crate) fn acquire_instance_lock(paths: &SandboxPaths) -> Result<InstanceLock, SandboxError> {
    create_private_dir(&paths.instance_dir())?;
    let lock_path = paths.instance_dir().join("sandbox.lock");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|e| SandboxError::Io(format!("open {}: {e}", lock_path.display())))?;
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        // SAFETY: `file` is open and valid for the duration of the `flock` call.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(SandboxError::Io(format!("lock {}: {}", lock_path.display(), std::io::Error::last_os_error())));
        }
    }
    Ok(InstanceLock { _file: file })
}

/// Non-blocking check for whether a live `yori-vm` supervisor holds `vm.lock`.
pub(crate) fn is_vm_lock_held(paths: &SandboxPaths) -> bool {
    let lock_path = paths.instance_dir().join("vm.lock");
    let Ok(file) = fs::OpenOptions::new().read(true).write(true).open(&lock_path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        // SAFETY: `file` is open and valid for the duration of the `flock` call.
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            let err = std::io::Error::last_os_error().raw_os_error();
            return err == Some(libc::EWOULDBLOCK) || err == Some(libc::EAGAIN);
        }
        // SAFETY: `file` holds the lock we just acquired; release before closing.
        let _ = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_UN) };
        false
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        false
    }
}

pub(crate) fn is_terminated(pid: Option<u32>, sock: &Path, paths: &SandboxPaths) -> bool {
    if is_vm_lock_held(paths) {
        return false;
    }
    #[cfg(unix)]
    if let Some(p) = pid {
        // SAFETY: `kill(pid, 0)` only checks process existence without sending a signal.
        let rc = unsafe { libc::kill(p as libc::pid_t, 0) };
        if rc == 0 {
            return false;
        }
        let err = std::io::Error::last_os_error();
        return err.raw_os_error() == Some(libc::ESRCH);
    }
    !sock.exists() || send_request(sock, &ControlRequest::Status, Duration::from_millis(500)).is_err()
}

/// Locate the `yori-vm` binary: `YORI_VM_BIN`, then beside the running
/// executable (`Yori.app/Contents/MacOS/yori-vm` or Cargo target dir).
pub fn locate_helper() -> Result<PathBuf, SandboxError> {
    if let Some(env_bin) = std::env::var_os(YORI_VM_BIN_ENV).filter(|v| !v.is_empty()) {
        let p = PathBuf::from(env_bin);
        if p.is_file() {
            return Ok(p);
        }
        return Err(SandboxError::HelperMissing(format!("{YORI_VM_BIN_ENV} points to missing binary {}", p.display())));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("yori-vm");
        if sibling.is_file() {
            return Ok(sibling);
        }
    }
    Err(SandboxError::HelperMissing(
        "yori-vm helper binary not found beside yori-app (set YORI_VM_BIN for local builds)".into(),
    ))
}

pub(crate) fn spawn_detached_helper(helper: &Path, launch_path: &Path) -> Result<(), SandboxError> {
    let mut cmd = Command::new(helper);
    cmd.arg("run").arg("--launch").arg(launch_path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: `setsid()` is async-signal-safe and detaches `yori-vm` into
        // its own session so quitting or upgrading `yori-app` keeps the VM alive.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }

    let mut child = cmd.spawn().map_err(|e| SandboxError::HelperFailed(format!("launch {}: {e}", helper.display())))?;
    // Reap exited helper children so `kill(pid, 0)` never sees zombies.
    let _ = thread::Builder::new().name("yori-vm-reaper".into()).spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Package a host project directory into either a `git bundle` (preserving full
/// git history cleanly) or a `.tar.gz` archive (for plain folders).
pub(crate) fn package_host_project(
    host_folder: &Path,
    staging_dir: &Path,
    project_name: &str,
) -> Result<(PathBuf, bool), SandboxError> {
    let stamp = std::process::id();
    if host_folder.join(".git").exists() {
        let bundle = staging_dir.join(format!("{project_name}-{stamp}.bundle"));
        let output = Command::new("git")
            .arg("-C")
            .arg(host_folder)
            .args(["bundle", "create"])
            .arg(&bundle)
            .arg("--all")
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| SandboxError::Io(format!("run git bundle: {e}")))?;
        if output.status.success() {
            return Ok((bundle, true));
        }
        let _ = fs::remove_file(&bundle);
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(SandboxError::Io(format!(
            "git bundle failed for '{}' (make at least one commit before cloning into sandbox): {detail}",
            host_folder.display()
        )));
    }

    let archive = staging_dir.join(format!("{project_name}-{stamp}.tar.gz"));
    let status = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(host_folder)
        .arg(".")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .status()
        .map_err(|e| SandboxError::Io(format!("run tar archive: {e}")))?;
    if !status.success() {
        let _ = fs::remove_file(&archive);
        return Err(SandboxError::Io(format!(
            "could not package '{}' for cloning into sandbox",
            host_folder.display()
        )));
    }
    Ok((archive, false))
}
