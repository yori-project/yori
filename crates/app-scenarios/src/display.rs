//! The display server a run's apps open their windows on: on Linux one Xvfb per
//! run, the harness's own, started with the run's first app person and stopped
//! when the run ends (and by the watchdog if the harness dies). It listens on
//! no TCP port, and its screen has room for each of the run's apps (at most
//! [`APPS`]) in a place of its own, so no window covers another (a covered
//! window draws nothing). No app is ever shown on the display
//! you're looking at: an app's environment is cleared, and given only this.
//!
//! On the Mac there is no display server to start: each app opens its own
//! window in the background (`YORI_APP_BACKGROUND=1`), as the smoke
//! checks' do.

use anyhow::{Context as _, Result, bail};
use std::io::BufRead as _;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use yori_scenario::Tracker;
use yori_scenario::has_exited;

/// The most apps in one run.
pub const APPS: usize = 3;

/// Each app's window, in logical pixels, unless its story asks for a
/// bigger one (`sized`).
pub(crate) const WINDOW: (f64, f64) = (960.0, 640.0);

/// The biggest window a story may ask for (`PersonBuilder::sized`): each
/// app has a place this big of its own on the screen.
pub(crate) const MOST: (f64, f64) = (1280.0, 900.0);

/// The screen: room for four of the biggest windows, two by two, so no
/// window covers another (a covered window draws nothing).
const SCREEN: &str = "2560x1800x24";

/// Where app number `slot` (from 0) puts its window, so none covers another.
pub(crate) fn place(slot: usize) -> (f64, f64) {
    ((slot % 2) as f64 * MOST.0, (slot / 2) as f64 * MOST.1)
}

/// How long Xvfb may take to say its display (it says it once it has
/// started; one that ends sooner fails at once): generous, as a loaded
/// machine (builds linking, another builder's tests) can hold a start up
/// for many seconds.
const START_WITHIN: Duration = Duration::from_secs(60);

/// The run's display server.
pub(crate) struct Display {
    /// What an app is given (`DISPLAY=:N`), or nothing on the Mac.
    env: Vec<(String, String)>,
    /// Xvfb, until stopped.
    child: Mutex<Option<Child>>,
    /// Its display's number, once it said it.
    number: Option<String>,
    tracker: Tracker,
}

impl Display {
    /// The run's display: on Linux, start Xvfb with its log in `root`.
    pub async fn start(root: &Path, tracker: Tracker) -> Result<Display> {
        if cfg!(target_os = "macos") {
            return Ok(Display { env: Vec::new(), child: Mutex::new(None), number: None, tracker });
        }
        let log = std::fs::File::create(root.join("xvfb.log")).context("making xvfb.log")?;
        // `-displayfd 1`: it writes the display's number to its stdout,
        // having found a free one. No TCP; its own process group, which
        // the watchdog kills if the harness dies.
        let mut child = Command::new("Xvfb")
            .args(["-displayfd", "1", "-screen", "0", SCREEN, "-nolisten", "tcp"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(log)
            .process_group(0)
            .spawn()
            .context("starting Xvfb for the run's apps (apt install xvfb)")?;
        let pid = child.id();
        if let Err(e) = tracker.guard(pid) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        let stdout = child.stdout.take().context("Xvfb's stdout")?;
        let read = tokio::task::spawn_blocking(move || {
            let mut line = String::new();
            std::io::BufReader::new(stdout).read_line(&mut line).map(|_| line)
        });
        let mut display = Display { env: Vec::new(), child: Mutex::new(Some(child)), number: None, tracker };
        let number = match tokio::time::timeout(START_WITHIN, read).await {
            Ok(Ok(Ok(line))) if !line.trim().is_empty() => line.trim().to_string(),
            other => {
                display.kill_now();
                let said = std::fs::read_to_string(root.join("xvfb.log")).unwrap_or_default();
                match other {
                    Err(_) => bail!("Xvfb didn't say its display within {} s:\n{said}", START_WITHIN.as_secs()),
                    _ => bail!("Xvfb ended without a display:\n{said}"),
                }
            }
        };
        if !number.chars().all(|c| c.is_ascii_digit()) {
            display.kill_now();
            bail!("Xvfb said its display is {number:?}");
        }
        // For the watchdog, which removes its socket and lock if it has to
        // kill it (`watchdog.rs`).
        std::fs::write(root.join("xvfb.pid"), pid.to_string()).context("writing xvfb.pid")?;
        std::fs::write(root.join("xvfb.display"), &number).context("writing xvfb.display")?;
        display.env = vec![("DISPLAY".into(), format!(":{number}"))];
        display.number = Some(number);
        Ok(display)
    }

    /// What an app on this display is given.
    pub fn env(&self) -> &[(String, String)] {
        &self.env
    }

    /// Its process id, while it runs.
    pub fn pid(&self) -> Option<u32> {
        self.child.lock().unwrap().as_ref().map(Child::id)
    }

    /// Stop it (once every app on it has gone): SIGTERM, so it removes its
    /// socket and lock, then SIGKILL if it hasn't ended within a few
    /// seconds. Once it has ended (never reaped before), the watchdog lets
    /// its group go, what a killed one left in `/tmp` is removed, and it is
    /// reaped.
    pub async fn stop(&self) {
        let Some(mut child) = self.child.lock().unwrap().take() else { return };
        let pid = child.id();
        signal_group(pid, libc::SIGTERM);
        let tracker = self.tracker.clone();
        let number = self.number.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let started = std::time::Instant::now();
            while !has_exited(pid) {
                if started.elapsed() > Duration::from_secs(5) {
                    signal_group(pid, libc::SIGKILL);
                    wait_exited(pid);
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            tracker.release(pid);
            remove_leftovers(number.as_deref(), pid);
            let _ = child.wait();
        })
        .await;
    }

    /// Kill it at once, without waiting for long (a world dropped
    /// unfinished): the watchdog lets its group go, and it is reaped.
    pub fn kill_now(&self) {
        if let Some(mut child) = self.child.lock().unwrap().take() {
            let pid = child.id();
            signal_group(pid, libc::SIGKILL);
            wait_exited(pid);
            self.tracker.release(pid);
            remove_leftovers(self.number.as_deref(), pid);
            let _ = child.wait();
        }
    }
}

/// What a killed Xvfb `pid` leaves of display `number` in `/tmp`: its
/// socket (with `-displayfd` it makes no lock file), removed only if
/// nothing answers there now; and a lock, if one names `pid`.
pub(crate) fn remove_leftovers(number: Option<&str>, pid: u32) {
    let Some(n) = number else { return };
    let socket = format!("/tmp/.X11-unix/X{n}");
    if std::os::unix::net::UnixStream::connect(&socket)
        .is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionRefused)
    {
        let _ = std::fs::remove_file(&socket);
    }
    let lock = format!("/tmp/.X{n}-lock");
    if std::fs::read_to_string(&lock).ok().and_then(|t| t.trim().parse::<u32>().ok()) == Some(pid) {
        let _ = std::fs::remove_file(&lock);
    }
}

/// Block until our child `pid` has exited, without reaping it.
pub(crate) fn wait_exited(pid: u32) {
    let id: libc::id_t = pid;
    loop {
        // SAFETY: `info` is a valid, writable siginfo_t for the call.
        let r = unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            libc::waitid(libc::P_PID, id, &mut info, libc::WEXITED | libc::WNOWAIT)
        };
        if r == 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            return;
        }
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        self.kill_now();
    }
}

/// Signal the process group `pgid` leads (one this harness started and
/// hasn't reaped).
pub(crate) fn signal_group(pgid: u32, signal: libc::c_int) {
    if let Ok(pgid) = libc::pid_t::try_from(pgid) {
        // SAFETY: kill has no memory effects; the group is one we started.
        unsafe {
            libc::kill(-pgid, signal);
        }
    }
}
