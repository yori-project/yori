//! The app's smoke checks: the real `yori-app` binary,
//! with scratch `YORI_HOME`, `YORI_APP_HOME` and `YORI_CONFIG_HOME`, against
//! a scratch daemon of its own, on a display server of the check's own
//! (Xvfb, or a headless Wayland compositor), driven only through its
//! automation socket. Ignored by plain `cargo test`; `just app-smoke`
//! starts the display server and runs them.
//!
//! Each check waits for conditions in the app's `state` (no fixed sleeps),
//! at most 10 s each, opens at most 12 terminals, and saves a `shot`
//! of the window when it fails. Another client, standing in for the
//! command line, starts and drives terminals where a check needs someone
//! else (`yori new` needs a terminal of its own to attach to).
//!
//! Each check's processes are stopped when it ends, failing or not, and by
//! a watchdog if the test process itself dies: the app, then the scratch
//! daemon and holders of its home (checked by their command lines), never
//! anything else.

use serde_json::{Value, json};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use yori_automation::AppSocket;
use yori_automation::state::{focused, pane, screen_rows, shown, shows, shows_line, summary};
use yori_client::{Client, Options, Size, StartTerminal, TerminalId};
use yori_proto::test_started::{ANY_PORT_VAR, TEST_STARTED_VAR};

#[path = "smoke/agents.rs"]
mod agents;
#[path = "smoke/blocks.rs"]
mod blocks;
#[path = "smoke/chat.rs"]
mod chat;
#[path = "smoke/handover.rs"]
mod handover;
#[path = "smoke/history.rs"]
mod history;
// Not smoke checks: the install recipe's tests, which need no display and
// run in `just check`. Here so the app has one integration test binary
// (docs/engineering/testing.md, "One test binary for each crate").
#[path = "install.rs"]
mod install;
#[cfg(all(unix, not(target_os = "macos")))]
#[path = "support/keyboard.rs"]
mod keyboard;
#[path = "smoke/languages.rs"]
mod languages;
#[path = "smoke/layout_files.rs"]
mod layout_files;
#[path = "smoke/m6.rs"]
mod m6;
#[cfg(all(unix, not(target_os = "macos")))]
#[path = "support/mozc.rs"]
mod mozc;
#[path = "smoke/notify.rs"]
mod notify;
#[cfg(all(unix, not(target_os = "macos")))]
#[path = "smoke/os_drop.rs"]
mod os_drop;
#[path = "smoke/part2.rs"]
mod part2;
#[cfg(all(unix, not(target_os = "macos")))]
#[path = "support/pointer.rs"]
mod pointer;
#[path = "smoke/quick_actions.rs"]
mod quick_actions;
#[path = "smoke/relay.rs"]
mod relay;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "smoke/sandbox_ux.rs"]
mod sandbox_ux;
#[path = "smoke/settings_machines.rs"]
mod settings_machines;
#[path = "smoke/snippets.rs"]
mod snippets;
#[path = "smoke/strip_drag.rs"]
mod strip_drag;
#[path = "smoke/strip_end.rs"]
mod strip_end;
#[cfg(all(unix, not(target_os = "macos")))]
#[path = "support/x11_drag.rs"]
mod x11_drag;

/// How long any one condition may take.
const WAIT: Duration = Duration::from_secs(10);

/// How long the app, or a daemon, may take to exit or restart on a busy
/// machine, as the scenario harness allows a process (its
/// `RESTART_TIMEOUT`; testing.md, Sharing the machine).
const PROCESS_WAIT: Duration = Duration::from_secs(60);

/// How long the window may take to settle ([`Smoke::until_settled`]): its
/// last frames drawn on a busy machine.
const SETTLE_WAIT: Duration = Duration::from_secs(30);

/// How often [`wait_until`] looks again.
const POLL: Duration = Duration::from_millis(25);

/// Look at `check` every [`POLL`] until it gives `Ok`, for at most
/// `within`: its value. Once the time is up, fail saying what was waited
/// for and what `check` saw last. The checks' one poll: [`Smoke::until`]
/// waits on the app's state with it, and every other condition (a file, a
/// process, a socket) is waited on with it too.
fn wait_until<T, S: std::fmt::Debug>(within: Duration, what: &str, mut check: impl FnMut() -> Result<T, S>) -> T {
    let started = Instant::now();
    loop {
        match check() {
            Ok(value) => return value,
            Err(seen) if started.elapsed() > within => {
                panic!("timed out after {within:?} waiting for {what}; last seen: {seen:?}")
            }
            Err(_) => std::thread::sleep(POLL),
        }
    }
}

/// What a check saw, as text: shown as it is (lines and all) when a wait
/// fails.
struct Seen(String);

impl std::fmt::Debug for Seen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The `yori` the daemon runs: `YORI_BIN`, or this workspace's, built now.
fn yori() -> PathBuf {
    static YORI: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    YORI.get_or_init(|| match std::env::var_os("YORI_BIN") {
        Some(bin) => Ok(PathBuf::from(bin)),
        None => build_binary("yori"),
    })
    .clone()
    .unwrap_or_else(|e| panic!("{e}"))
}

/// How long the first condition after a launch may take: it waits for the
/// daemon the app starts, which may be slow to listen on a busy machine,
/// as the scenario harness allows (its `DAEMON_START_TIMEOUT`).
const DAEMON_START: Duration = Duration::from_secs(60);

/// How long the app may take to open its socket once started: a debug
/// build first reads in much of its binary, which on a busy disk (just
/// linked, another build writing, another builder's tests) takes far
/// longer than [`WAIT`], as the scenario harness allows (its
/// `OPENS_WITHIN`).
const APP_START: Duration = Duration::from_secs(60);

/// `cargo build --workspace --bin <binary>` into the target directory
/// this test was built in.
fn build_binary(binary: &str) -> Result<PathBuf, String> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut build = Command::new(&cargo);
    // As every test build asks for it, the whole workspace's features with
    // only `binary` built: the one `just check`'s test build made, so this
    // builds nothing unless the code changed since (docs/engineering/testing.md,
    // "One build").
    build
        .args([
            "build",
            "--quiet",
            "--locked",
            "--workspace",
            "--bin",
            binary,
            "--message-format=json-render-diagnostics",
        ])
        .current_dir(workspace);
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    let exe = std::env::current_exe().map_err(|e| format!("finding this test binary: {e}"))?;
    if let Some(target) = exe.ancestors().skip(1).take(3).find(|d| d.join("CACHEDIR.TAG").is_file()) {
        build.arg("--target-dir").arg(target);
    }
    // Without the variables cargo set for this test (its package's name,
    // folder and the like): a build script that watches them (ring's
    // does) would otherwise see them change from `cargo test`'s build,
    // and rebuild ring and everything on it here, then again at the next
    // `cargo test`, every run: long enough that a check's helper process
    // building it too missed its time.
    for (name, _) in std::env::vars_os() {
        let name = name.to_string_lossy();
        let set_by_cargo = name.starts_with("CARGO_PKG_")
            || name.starts_with("CARGO_BIN_EXE_")
            || [
                "CARGO_MANIFEST_DIR",
                "CARGO_MANIFEST_PATH",
                "CARGO_MANIFEST_LINKS",
                "CARGO_CRATE_NAME",
                "CARGO_BIN_NAME",
                "CARGO_PRIMARY_PACKAGE",
                "CARGO_TARGET_TMPDIR",
                "CARGO_RUSTC_CURRENT_DIR",
            ]
            .contains(&name.as_ref());
        if set_by_cargo {
            build.env_remove(name.as_ref());
        }
    }
    build.stdin(Stdio::null()).stderr(Stdio::inherit());
    let out = build.output().map_err(|e| format!("running {cargo:?} to build {binary}: {e}"))?;
    if !out.status.success() {
        return Err(format!("`cargo build --workspace --bin {binary}` failed ({})", out.status));
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|m| m["reason"] == "compiler-artifact")
        .filter_map(|m| m["executable"].as_str().map(PathBuf::from))
        .rfind(|p| p.file_stem().is_some_and(|s| s == binary))
        .ok_or_else(|| format!("`cargo build --workspace --bin {binary}` didn't report a {binary} binary"))
}

/// The headless compositors `just app-smoke wayland` started, one for
/// each slot, in slot order: each one's runtime folder
/// (`YORI_SMOKE_RUNTIME/<slot>`) and Wayland display (`YORI_SMOKE_WAYLAND`
/// names them, space-separated). None on X11 and the Mac.
fn compositors() -> Option<Vec<(String, String)>> {
    let displays = std::env::var("YORI_SMOKE_WAYLAND").ok()?;
    let runtime = std::env::var("YORI_SMOKE_RUNTIME").expect("YORI_SMOKE_RUNTIME with YORI_SMOKE_WAYLAND");
    Some(displays.split_whitespace().enumerate().map(|(i, d)| (format!("{runtime}/{i}"), d.to_string())).collect())
}

/// The display server `just app-smoke` started for the check in `slot`;
/// never the person's own (the app is given only this one). On Wayland
/// the slot's compositor of its own.
fn display_env(slot: usize) -> Vec<(String, String)> {
    if cfg!(target_os = "macos") {
        // Windows open in the logged-in user's session.
        return Vec::new();
    }
    if let Some(compositors) = compositors() {
        let (runtime, display) =
            compositors.get(slot).cloned().unwrap_or_else(|| panic!("no compositor for slot {slot}"));
        return vec![("WAYLAND_DISPLAY".into(), display), ("XDG_RUNTIME_DIR".into(), runtime)];
    }
    if let Ok(display) = std::env::var("YORI_SMOKE_DISPLAY") {
        return vec![("DISPLAY".into(), display)];
    }
    panic!("the smoke checks need a display server of their own: run them with `just app-smoke`, which starts one")
}

/// (These statics, and [`ALONE`]'s lock, coordinate the checks as threads
/// of one test process: `just app-smoke` runs them with `cargo test`,
/// never nextest, which would run each check in a process of its own,
/// sharing nothing; `just check` passes over them, `#[ignore]`d.)
///
/// Which quarter of the display server's 1920 × 1280 screen each check's
/// window has, so checks running side by side never cover one another: a
/// covered window draws nothing, and what it draws is what
/// many checks look at. On Wayland the compositor places windows itself
/// (all in the middle), so there a slot is a headless compositor of its
/// own (`just app-smoke wayland` starts three), with its screen, its
/// keyboard (layout and locks) and its clipboard the check's alone.
static SLOTS: std::sync::Mutex<[bool; 4]> = std::sync::Mutex::new([false; 4]);

/// Every check holds it to read while it runs ([`Smoke::build`]); `idle`,
/// which measures the app at rest, holds it to write, so it runs alone:
/// other checks' load moves the round trips its machines measure, and a
/// real move is redrawn. When `just
/// app-smoke both` runs the two backends at once, each in a test process
/// of its own, the same holds across both through the host's locks
/// ([`HostTurn`]): a check running alone has the whole host.
static ALONE: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// A check's hold on the host's locks, shared or alone, while
/// `YORI_SMOKE_SHARED` names the folder `just app-smoke both` made for
/// its backends' test processes; nothing for one backend's run. Two
/// `flock`s on files there: `turns`, which every check holds shared while
/// it runs and a check running alone holds exclusive, and `gate`, which a
/// check passes (shared, let go at once) before taking its turn and one
/// waiting to run alone holds exclusive, so that no check on either
/// backend starts meanwhile and it waits only for those already running.
/// A lock is let go when its file is closed, here or by the process
/// dying, so a killed run never leaves one held.
struct HostTurn(#[allow(dead_code)] Vec<std::fs::File>);

impl HostTurn {
    fn take(alone: bool) -> HostTurn {
        let Some(dir) = std::env::var_os("YORI_SMOKE_SHARED").map(PathBuf::from) else {
            return HostTurn(Vec::new());
        };
        // The helper check of `a_check_killed_midway_leaves_nothing_behind`
        // runs in its parent check's turn, which holds the host already:
        // waiting at the gate behind a check waiting for that parent would
        // never end.
        if std::env::var_os("YORI_SMOKE_KILLED_REPORT").is_some() {
            return HostTurn(Vec::new());
        }
        let lock = |name: &str, exclusive: bool| {
            use std::os::fd::AsRawFd as _;
            let path = dir.join(name);
            let file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .unwrap_or_else(|e| panic!("opening {}: {e}", path.display()));
            let op = if exclusive { libc::LOCK_EX } else { libc::LOCK_SH };
            // SAFETY: flock(2) on a file this owns, open for the call.
            while unsafe { libc::flock(file.as_raw_fd(), op) } != 0 {
                let e = std::io::Error::last_os_error();
                assert_eq!(e.kind(), std::io::ErrorKind::Interrupted, "locking {}: {e}", path.display());
            }
            file
        };
        if alone {
            let gate = lock("gate", true);
            HostTurn(vec![gate, lock("turns", true)])
        } else {
            let gate = lock("gate", false);
            let turns = lock("turns", false);
            drop(gate);
            HostTurn(vec![turns])
        }
    }
}

std::thread_local! {
    /// This thread's check holds [`ALONE`] to write already.
    static RUNS_ALONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// How many turns this thread's check holds (a check may make a second
    /// scratch machine while it has one; it reads [`ALONE`] once).
    static TURNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A check's turn beside the others (none while one runs alone).
enum Turn {
    Shared(#[allow(dead_code)] std::sync::RwLockReadGuard<'static, ()>, #[allow(dead_code)] HostTurn),
    /// A second machine of a check that has its turn already.
    Nested,
    Alone,
}

impl Turn {
    fn take() -> Turn {
        if RUNS_ALONE.with(|a| a.get()) {
            return Turn::Alone;
        }
        let held = TURNS.with(|t| t.replace(t.get() + 1));
        if held > 0 {
            return Turn::Nested;
        }
        // This process's turn, then the host's (both backends at once).
        let turn = ALONE.read().unwrap_or_else(|e| e.into_inner());
        Turn::Shared(turn, HostTurn::take(false))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if !matches!(self, Turn::Alone) {
            TURNS.with(|t| t.set(t.get().saturating_sub(1)));
        }
    }
}

/// Run this check alone, with no other check beside it, until dropped: in
/// this process, and with `just app-smoke both`, on the other backend too.
struct Alone(#[allow(dead_code)] std::sync::RwLockWriteGuard<'static, ()>, #[allow(dead_code)] HostTurn);

impl Alone {
    fn take() -> Alone {
        // This process's checks first, so it holds the host's gate only
        // while it waits for the other backend's.
        let guard = ALONE.write().unwrap_or_else(|e| e.into_inner());
        let host = HostTurn::take(true);
        RUNS_ALONE.with(|a| a.set(true));
        Alone(guard, host)
    }
}

impl Drop for Alone {
    fn drop(&mut self) {
        RUNS_ALONE.with(|a| a.set(false));
    }
}

/// A quarter of the screen (on Wayland a compositor), held until dropped.
struct Slot(usize);

impl Drop for Slot {
    fn drop(&mut self) {
        SLOTS.lock().unwrap_or_else(|e| e.into_inner())[self.0] = false;
    }
}

/// The checks waiting for a quarter of the screen, by ticket, first come
/// first served: only the first may take one that comes free, so a check
/// that started waiting is never passed again and again by checks that
/// started later (on Wayland, with one quarter and three checks at once,
/// `jump` and `ime` waited out the bound behind later checks, 2026-11-12).
static WAITING: std::sync::Mutex<std::collections::VecDeque<u64>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());
static NEXT_TICKET: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A free quarter of the screen (on Wayland a free compositor), waiting
/// for one if need be, in turn. On X11 the last quarter is kept for the
/// check that's killed midway, run as a process of its own; on Wayland
/// that one has its parent's compositor, on which the parent, holding the
/// slot meanwhile, has no window.
fn take_slot() -> Slot {
    if std::env::var_os("YORI_SMOKE_KILLED_REPORT").is_some() {
        if compositors().is_none() {
            return Slot(3);
        }
        let parent = std::env::var("YORI_SMOKE_KILLED_SLOT").ok().and_then(|s| s.parse().ok());
        return Slot(parent.expect("YORI_SMOKE_KILLED_SLOT with YORI_SMOKE_KILLED_REPORT"));
    }
    let free = compositors().map_or(3, |c| c.len().min(4));
    let ticket = NEXT_TICKET.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    WAITING.lock().unwrap_or_else(|e| e.into_inner()).push_back(ticket);
    let started = Instant::now();
    loop {
        {
            let mut waiting = WAITING.lock().unwrap_or_else(|e| e.into_inner());
            if waiting.front() == Some(&ticket) {
                let mut slots = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(i) = slots.iter().take(free).position(|taken| !taken) {
                    slots[i] = true;
                    waiting.pop_front();
                    return Slot(i);
                }
            }
            if started.elapsed() >= 30 * WAIT {
                // Out of the queue, so the checks behind it still get theirs.
                waiting.retain(|t| *t != ticket);
                drop(waiting);
                panic!("no quarter of the screen came free");
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// One check's scratch machine and its app.
struct Smoke {
    name: &'static str,
    /// Its quarter of the shared screen (on Wayland its compositor); none
    /// on an X server of its own.
    _slot: Option<Slot>,
    root: PathBuf,
    home: PathBuf,
    app_home: PathBuf,
    /// `YORI_CONFIG_HOME`: `settings.toml`, `keys.toml`, `themes/`.
    config: PathBuf,
    builds: PathBuf,
    env: Vec<(String, String)>,
    app: Option<Child>,
    /// The app binary [`Smoke::launch`] starts: this build's, unless a
    /// check installed one.
    binary: PathBuf,
    watchdog: Option<Child>,
    runtime: tokio::runtime::Runtime,
    client: Option<std::sync::Arc<Client>>,
    /// An X server of this check's own, when it types real key events
    /// (the app's display is then this one, and only its).
    own_x: Option<(Child, String)>,
    /// Fcitx 5 of this check's own (the input matrix), in its own process group.
    fcitx: Option<Child>,
    /// Other scratch machines this one dials.
    peers: Vec<Peer>,
    /// Its turn beside the other checks (let go last).
    _turn: Turn,
}

const WATCHDOG: &str = r#"
cat >/dev/null
root=$1; home=$2; builds=$3
# A process's command line, on Linux and macOS alike.
cmd() { ps -ww -o command= -p "$1" 2>/dev/null; }
# Whether process $1's environment names this check's home: its daemon
# (which runs from the yori binary, not builds/), never a process that
# took a reused pid.
# On Linux the daemon isn't dumpable (it holds its key), so its environment
# is root's: then it is ours if /proc/locks says it holds the flock on this
# home's daemon.lock, which only a daemon of this home can.
ours() {
  if [ -r "/proc/$1/environ" ]; then tr '\0' '\n' <"/proc/$1/environ" | grep -qxF "YORI_HOME=$home"
  elif [ -e "/proc/$1" ]; then
    # The pid this home's lock names, holding a flock on a file of that
    # inode, read from /proc/locks, never by taking the lock (a starting
    # daemon must get it). An inode alone is unique only per filesystem.
    [ "$(tr -dc 0-9 <"$home/daemon.lock" 2>/dev/null)" = "$1" ] &&
    ino=$(stat -c %i "$home/daemon.lock" 2>/dev/null) && [ -n "$ino" ] &&
      awk -v p="$1" -v i=":$ino" '$2 == "FLOCK" && $5 == p && substr($6, length($6) - length(i) + 1) == i { f = 1 } END { exit !f }' /proc/locks
  else ps -E -ww -o command= -p "$1" 2>/dev/null | tr ' ' '\n' | grep -qxF "YORI_HOME=$home"; fi
}
pid=$(cat "$root/app.pid" 2>/dev/null)
[ -n "$pid" ] && cmd "$pid" | grep -q yori-app && kill -9 "$pid" 2>/dev/null
pid=$(tr -dc 0-9 <"$home/daemon.lock" 2>/dev/null)
[ -n "$pid" ] && cmd "$pid" | grep -q ' daemon' && ours "$pid" && { kill -9 "$pid"; kill -9 "-$pid"; } 2>/dev/null
for s in "$home"/holders/*.sock; do
  pid=$(basename "$s" .sock)
  cmd "$pid" | grep -q -- "holder --home $home " && { kill -9 "$pid"; kill -9 "-$pid"; } 2>/dev/null
done
pid=$(cat "$root/fcitx.pgid" 2>/dev/null)
[ -n "$pid" ] && cmd "$pid" | grep -q dbus-run-session && kill -9 "-$pid" 2>/dev/null
pid=$(cat "$root/xvfb.pid" 2>/dev/null)
if [ -n "$pid" ] && cmd "$pid" | grep -q Xvfb; then
  kill -9 "$pid" 2>/dev/null
  # What the killed Xvfb left in /tmp, once it has gone: its socket, only
  # while it is the very file it made (the device and inode recorded when
  # it started), and a lock only if one names it.
  n=$(tr -dc 0-9 <"$root/xvfb.display" 2>/dev/null)
  for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
  if [ -n "$n" ] && ! kill -0 "$pid" 2>/dev/null; then
    made=$(cat "$root/xvfb.socket" 2>/dev/null)
    [ -n "$made" ] && [ "$(stat -c %d:%i "/tmp/.X11-unix/X$n" 2>/dev/null)" = "$made" ] && rm -f "/tmp/.X11-unix/X$n"
    [ "$(tr -dc 0-9 <"/tmp/.X$n-lock" 2>/dev/null)" = "$pid" ] && rm -f "/tmp/.X$n-lock"
  fi
fi
rm -rf "$root" "$builds"
"#;

/// Start an X server of a check's own (Xvfb, its own display number,
/// listening on no network): its process and display name.
fn start_own_x11(root: &Path) -> (Child, String) {
    use std::os::unix::process::CommandExt as _;
    let mut fds = [0; 2];
    // SAFETY: a valid array of two fds for pipe(2) to fill.
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0, "pipe: {}", std::io::Error::last_os_error());
    let (read, write) = (fds[0], fds[1]);
    let mut command = Command::new("Xvfb");
    command
        .args(["-displayfd", "3", "-screen", "0", "1280x800x24", "-nolisten", "tcp"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(root.join("xvfb.log")).unwrap());
    // SAFETY: only async-signal-safe calls between fork and exec: the
    // pipe's write end becomes fd 3, where -displayfd writes the display.
    unsafe {
        command.pre_exec(move || {
            if libc::dup2(write, 3) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn().expect("starting Xvfb (apt install xvfb)");
    // SAFETY: our own write end, closed once, so the read sees EOF if Xvfb dies.
    unsafe { libc::close(write) };
    std::fs::write(root.join("xvfb.pid"), child.id().to_string()).unwrap();
    // SAFETY: our own read end, owned by the file from here on.
    let mut pipe = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(read) };
    let mut display = String::new();
    let mut buf = [0u8; 16];
    loop {
        let n = std::io::Read::read(&mut pipe, &mut buf).unwrap_or(0);
        if n == 0 {
            break;
        }
        display.push_str(&String::from_utf8_lossy(&buf[..n]));
        if display.contains('\n') {
            break;
        }
    }
    let display = display.trim();
    assert!(!display.is_empty(), "Xvfb didn't start: {}", std::fs::read_to_string(root.join("xvfb.log")).unwrap());
    // For the watchdog and `stop_own_x11`, which remove what a killed one
    // leaves in /tmp: its display, and its socket's device and inode, the
    // proof that a socket there later is still the one it made.
    std::fs::write(root.join("xvfb.display"), display).unwrap();
    if let Some(id) = x11_socket_id(display) {
        std::fs::write(root.join("xvfb.socket"), id).unwrap();
    }
    (child, format!(":{display}"))
}

/// The device and inode (`dev:inode`, as `stat -c %d:%i` says them) of the
/// socket file of X display `number` in /tmp, if there is one.
fn x11_socket_id(number: &str) -> Option<String> {
    use std::os::unix::fs::MetadataExt as _;
    let m = std::fs::symlink_metadata(format!("/tmp/.X11-unix/X{number}")).ok()?;
    Some(format!("{}:{}", m.dev(), m.ino()))
}

/// Stop a check's own Xvfb: SIGTERM, so it removes its socket (and lock)
/// itself, then SIGKILL if it hasn't ended within 5 s; then what it left in
/// /tmp is removed ([`remove_x11_leftovers`]).
fn stop_own_x11(mut x: Child, display: &str, root: &Path) {
    // SAFETY: a plain kill(2) of our own child, not reaped yet.
    unsafe { libc::kill(x.id() as i32, libc::SIGTERM) };
    let started = Instant::now();
    while x.try_wait().ok().flatten().is_none() {
        if started.elapsed() > Duration::from_secs(5) {
            let _ = x.kill();
            let _ = x.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    remove_x11_leftovers(display.trim_start_matches(':'), root);
}

/// What a check's Xvfb on display `number`, ended, left in /tmp when it was
/// killed: its socket, removed only while it is the very file that Xvfb
/// made (the device and inode `root/xvfb.socket` recorded when it started),
/// so another X server's socket, or one made since on the same number, is
/// never touched; and a lock, if one names the pid in `root/xvfb.pid`.
fn remove_x11_leftovers(number: &str, root: &Path) {
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return;
    }
    let made = std::fs::read_to_string(root.join("xvfb.socket")).ok();
    if made.is_some() && x11_socket_id(number) == made {
        let _ = std::fs::remove_file(format!("/tmp/.X11-unix/X{number}"));
    }
    let pid = std::fs::read_to_string(root.join("xvfb.pid")).ok().and_then(|p| p.trim().parse::<u32>().ok());
    let lock = PathBuf::from(format!("/tmp/.X{number}-lock"));
    let named = std::fs::read_to_string(&lock).ok().and_then(|l| l.trim().parse::<u32>().ok());
    if pid.is_some() && named == pid && !pid.is_some_and(runs) {
        let _ = std::fs::remove_file(&lock);
    }
}

#[test]
fn a_killed_check_xvfb_leaves_no_socket_behind() {
    if cfg!(target_os = "macos") || Command::new("Xvfb").arg("-help").stderr(Stdio::null()).status().is_err() {
        return;
    }
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("xvfb-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    // Killed outright: its socket stays, and is removed as its own.
    let (mut x, display) = start_own_x11(&root);
    let number = display.trim_start_matches(':').to_string();
    let socket = format!("/tmp/.X11-unix/X{number}");
    x.kill().unwrap();
    x.wait().unwrap();
    let left = Path::new(&socket).exists();
    // Someone else's file in its place (another server's, since) is left alone.
    if left {
        std::fs::write(root.join("xvfb.socket"), "1:1").unwrap();
        remove_x11_leftovers(&number, &root);
        assert!(Path::new(&socket).exists(), "removed a socket that wasn't its own");
        std::fs::write(root.join("xvfb.socket"), x11_socket_id(&number).unwrap()).unwrap();
    }
    remove_x11_leftovers(&number, &root);
    assert!(!Path::new(&socket).exists(), "a killed Xvfb left {socket}");
    // Stopped as a check stops it: nothing left either.
    let (x, display) = start_own_x11(&root);
    let number = display.trim_start_matches(':').to_string();
    stop_own_x11(x, &display, &root);
    assert!(!Path::new(&format!("/tmp/.X11-unix/X{number}")).exists(), "a stopped Xvfb left its socket");
    assert!(!Path::new(&format!("/tmp/.X{number}-lock")).exists(), "a stopped Xvfb left its lock");
    let _ = std::fs::remove_dir_all(&root);
}

impl Smoke {
    /// A scratch machine for check `name`, its app launched.
    fn new(name: &'static str) -> Smoke {
        Smoke::with_settings(name, None, (960.0, 640.0), &[])
    }

    /// A scratch machine for check `name` whose `settings.toml` is
    /// `settings`, its window `window` logical pixels big, the app given
    /// `extra` environment besides.
    fn with_settings(name: &'static str, settings: Option<&str>, window: (f64, f64), extra: &[(&str, &str)]) -> Smoke {
        let mut smoke = Smoke::build(name, settings, window, extra, false, false);
        smoke.launch();
        smoke
    }

    /// A scratch machine for check `name`, its app not launched yet.
    fn unlaunched(name: &'static str) -> Smoke {
        Smoke::build(name, None, (960.0, 640.0), &[], false, false)
    }

    /// A scratch machine for check `name`, its app on an X server of the
    /// check's own, so the check can type real key events into it with
    /// the X server's layout (`xdotool`, `setxkbmap`) and focus it without
    /// touching any other check's window.
    #[cfg(not(target_os = "macos"))]
    fn on_own_x11(name: &'static str) -> Smoke {
        let mut smoke = Smoke::build(name, None, (960.0, 640.0), &[], true, false);
        smoke.launch();
        smoke
    }

    /// A scratch machine for the input matrix: on X11 its own X server, on
    /// Wayland its slot's compositor; `settings` its `settings.toml`; and
    /// with `fcitx`, Fcitx 5 with Mozc as the input method, started first
    /// on that display only, in a session bus of its own.
    #[cfg(not(target_os = "macos"))]
    fn for_matrix(name: &'static str, settings: Option<&str>, fcitx: bool) -> Smoke {
        let own_x = std::env::var_os("YORI_SMOKE_WAYLAND").is_none();
        let mut smoke = Smoke::build(name, settings, (960.0, 640.0), &[], own_x, fcitx);
        smoke.launch();
        smoke
    }

    fn build(
        name: &'static str,
        settings: Option<&str>,
        window: (f64, f64),
        extra: &[(&str, &str)],
        own_x: bool,
        fcitx: bool,
    ) -> Smoke {
        // Its turn first, before anything is started or a quarter of the
        // screen is held (a check running alone may be waiting for one).
        let turn = Turn::take();
        let mut template = *b"/tmp/yori-XXXXXX\0";
        // SAFETY: a writable NUL-terminated template that outlives the call.
        let made = unsafe { libc::mkdtemp(template.as_mut_ptr().cast()) };
        assert!(!made.is_null(), "mkdtemp: {}", std::io::Error::last_os_error());
        let root = PathBuf::from(std::str::from_utf8(&template[..template.len() - 1]).unwrap());
        let (home, app_home, config, h) = (root.join("home"), root.join("app"), root.join("config"), root.join("h"));
        for dir in [&home, &config, &h] {
            std::fs::create_dir_all(dir).unwrap();
        }
        // The plain `$ ` prompt the checks wait for, on every system: the
        // Mac's /etc/profile sets `host:dir user$ `, and a login shell
        // reads ~/.profile after it.
        std::fs::write(h.join(".profile"), "PS1='$ '\n").unwrap();
        if let Some(settings) = settings {
            std::fs::write(config.join("settings.toml"), settings).unwrap();
        }
        // Its daemon is never on a LAN: no announcing, no
        // looking; and if it listens (a member invited here), on loopback
        // only, on a port the OS picks for it (`ANY_PORT_VAR`), never
        // one picked here and let go, which anything else could take
        // meanwhile.
        let network = "[network]\nlan = false\nlisten = [\"127.0.0.1\"]\n";
        std::fs::write(home.join("config.toml"), network).unwrap();
        // A daemon copies its binary into `builds/`: on disk, not in /tmp.
        let builds = Path::new(env!("CARGO_TARGET_TMPDIR")).join(root.file_name().unwrap());
        std::fs::create_dir_all(&builds).unwrap();
        std::os::unix::fs::symlink(&builds, home.join("builds")).unwrap();
        let mut env: Vec<(String, String)> = vec![
            ("HOME".into(), h.display().to_string()),
            ("PATH".into(), "/usr/bin:/bin".into()),
            ("SHELL".into(), "/bin/sh".into()),
            ("USER".into(), "test".into()),
            ("YORI_HOME".into(), home.display().to_string()),
            ("YORI_APP_HOME".into(), app_home.display().to_string()),
            ("YORI_CONFIG_HOME".into(), config.display().to_string()),
            ("YORI_BIN".into(), yori().display().to_string()),
            // Open the window without taking the keyboard focus.
            ("YORI_APP_BACKGROUND".into(), "1".into()),
            // A UTF-8 locale, as a person's: dead keys compose by its table.
            ("LANG".into(), "C.UTF-8".into()),
            // Git, which the daemon runs for the pane bar and the changes
            // view, never reads this host's settings.
            ("GIT_CONFIG_GLOBAL".into(), "/dev/null".into()),
            ("GIT_CONFIG_SYSTEM".into(), "/dev/null".into()),
            // A test's daemon, which alone takes the settings for tests.
            (TEST_STARTED_VAR.into(), "1".into()),
            // A daemon that listens does on a port the OS picks, as the
            // scenario harness's do.
            (ANY_PORT_VAR.into(), "1".into()),
        ];
        // The short timers (testing.md, "Timers in tests"), for the app, its
        // daemon and every `yori` and peer, but in a check that measures
        // what the app does at the real timers' pace.
        if !REAL_TIMERS.contains(&name) {
            let (k, v) = yori_proto::timers::short_env();
            env.push((k.into(), v.into()));
        }
        let own_x = own_x.then(|| start_own_x11(&root));
        let watchdog = Command::new("/bin/sh")
            .args(["-c", WATCHDOG, "watchdog"])
            .arg(&root)
            .arg(&home)
            .arg(&builds)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("starting the watchdog");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        // Its slot (none on an X server of its own), then its display: on
        // Wayland the slot is the compositor the app is given.
        let slot = own_x.is_none().then(take_slot);
        match &own_x {
            Some((_, display)) => env.push(("DISPLAY".into(), display.clone())),
            None => env.extend(display_env(slot.as_ref().map_or(0, |s| s.0))),
        }
        env.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        // The window in a quarter of the screen of its own: a layout with
        // no tabs, which opens as a first launch does, sized and placed.
        // On an X server of its own (1280 × 800) the window has the screen
        // to itself, at its corner: a quarter of the shared screen's
        // 1920 × 1280 would put it partly off this one, where the real
        // pointer can't reach (the input matrix's clicks landed rows away).
        // On a compositor of its own (Wayland), which places it, its corner too.
        let quarter = |slot: &Slot| ((slot.0 % 2) * 960, (slot.0 / 2) * 640);
        let (x, y) = slot.as_ref().filter(|_| compositors().is_none()).map_or((0, 0), quarter);
        std::fs::create_dir_all(&app_home).unwrap();
        let layout = json!({
            "version": 1,
            "window": {"width": window.0, "height": window.1, "x": x, "y": y,
                       "sidebar_width": 260.0, "sidebar_visible": true},
            "tabs": [],
            "active": 0,
        });
        std::fs::write(app_home.join("layout.json"), layout.to_string()).unwrap();
        // Only Fcitx changes it here, and only off the Mac.
        #[cfg_attr(target_os = "macos", allow(unused_mut))]
        let mut smoke = Smoke {
            name,
            _slot: slot,
            root,
            home,
            app_home,
            config,
            builds,
            env,
            app: None,
            binary: PathBuf::from(env!("CARGO_BIN_EXE_yori-app")),
            watchdog: Some(watchdog),
            runtime,
            client: None,
            own_x,
            fcitx: None,
            peers: Vec::new(),
            _turn: turn,
        };
        #[cfg(not(target_os = "macos"))]
        if fcitx {
            smoke.start_fcitx();
        }
        #[cfg(target_os = "macos")]
        let _ = fcitx;
        smoke
    }

    /// Start Fcitx 5 with Mozc active on this check's display (its own X
    /// server, or its slot's compositor), in a session bus of its own and
    /// a process group of its own, with a scratch home and config; then
    /// the app is started with it as its input method. Never on anyone
    /// else's display or session.
    #[cfg(not(target_os = "macos"))]
    fn start_fcitx(&mut self) {
        use std::os::unix::process::CommandExt as _;
        let base = self.root.join("fcitx");
        let config = base.join("config/fcitx5");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::create_dir_all(base.join("home")).unwrap();
        std::fs::write(
            config.join("profile"),
            "[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=mozc\n\n\
             [Groups/0/Items/0]\nName=keyboard-us\nLayout=\n\n\
             [Groups/0/Items/1]\nName=mozc\nLayout=\n\n[GroupOrder]\n0=Default\n",
        )
        .unwrap();
        std::fs::write(config.join("config"), "[Behavior]\nActiveByDefault=True\nShareInputState=No\n").unwrap();
        // The composition handed to the app to draw (XIM's on-the-spot),
        // as the app asks, not drawn by Fcitx in a window of its own.
        std::fs::create_dir_all(config.join("conf")).unwrap();
        std::fs::write(config.join("conf/xim.conf"), "UseOnTheSpot=True\n").unwrap();
        let mut command = Command::new("dbus-run-session");
        command
            .args([
                "--",
                "fcitx5",
                "--disable=classicui,clipboard,notificationitem,kimpanel,notifications,emoji,quickphrase,spell,unicode,imselector,virtualkeyboard",
            ])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", base.join("home"))
            .env("XDG_CONFIG_HOME", base.join("config"))
            .env("XDG_DATA_HOME", base.join("data"))
            .env("XDG_CACHE_HOME", base.join("cache"))
            .env("LANG", "C.UTF-8")
            .stdin(Stdio::null())
            .stdout(std::fs::File::create(base.join("fcitx.log")).unwrap())
            .stderr(std::fs::File::create(base.join("fcitx.err")).unwrap())
            .process_group(0);
        for (k, v) in &self.env {
            if ["DISPLAY", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"].contains(&k.as_str()) {
                command.env(k, v);
            }
        }
        let child = command.spawn().expect("starting fcitx5 (apt install fcitx5 fcitx5-mozc)");
        std::fs::write(self.root.join("fcitx.pgid"), child.id().to_string()).unwrap();
        self.fcitx = Some(child);
        let wayland = !self.env.iter().any(|(k, _)| k == "DISPLAY");
        wait_until(WAIT, "fcitx5 to start", || {
            let ready = if wayland {
                let log = std::fs::read_to_string(base.join("fcitx.err")).unwrap_or_default()
                    + &std::fs::read_to_string(base.join("fcitx.log")).unwrap_or_default();
                log.contains("waylandim")
            } else {
                self.on_x("xprop", &["-root", "XIM_SERVERS"]).contains("@server=fcitx")
            };
            if ready { Ok(()) } else { Err(Seen(std::fs::read_to_string(base.join("fcitx.err")).unwrap_or_default())) }
        });
        if !wayland {
            self.env.push(("XMODIFIERS".into(), "@im=fcitx".into()));
        }
    }

    /// Stop this check's Fcitx 5: its whole process group (the bus, fcitx5
    /// and Mozc's server).
    fn stop_fcitx(&mut self) {
        if let Some(mut child) = self.fcitx.take() {
            // SAFETY: a plain kill(2) of our own child's process group.
            unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
            let _ = child.wait();
            // Its log, kept beside the failure shots.
            let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("app-smoke");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::copy(
                self.root.join("fcitx/fcitx.err"),
                dir.join(format!("{}-fcitx-{}.log", self.name, std::process::id())),
            );
        }
    }

    /// Run `tool` (`xdotool`, `setxkbmap`) on this check's own X server.
    #[cfg(not(target_os = "macos"))]
    fn on_x(&self, tool: &str, args: &[&str]) -> String {
        let (_, display) = self.own_x.as_ref().expect("a check on its own X server");
        let out = Command::new(tool)
            .args(args)
            .env_clear()
            .env("DISPLAY", display)
            .env("PATH", "/usr/bin:/bin")
            .stdin(Stdio::null())
            .output()
            .unwrap_or_else(|e| panic!("running {tool}: {e}"));
        assert!(out.status.success(), "{tool} {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// The runtime folder of this check's compositor of its own, on Wayland.
    #[cfg(not(target_os = "macos"))]
    fn wayland_runtime(&self) -> PathBuf {
        let runtime = self.env.iter().find(|(k, _)| k == "XDG_RUNTIME_DIR").expect("a check on a compositor");
        PathBuf::from(&runtime.1)
    }

    /// The Wayland socket of this check's compositor of its own, which the
    /// app is given: virtual keyboards and pointers on it reach only this
    /// check's window.
    #[cfg(not(target_os = "macos"))]
    fn wayland_socket(&self) -> PathBuf {
        let display = self.env.iter().find(|(k, _)| k == "WAYLAND_DISPLAY").expect("a check on a compositor");
        self.wayland_runtime().join(&display.1)
    }

    /// The control socket of this check's compositor of its own (sway's
    /// IPC, for `swaymsg -s`).
    #[cfg(not(target_os = "macos"))]
    fn sway_ipc(&self) -> PathBuf {
        std::fs::read_dir(self.wayland_runtime())
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("sway-ipc.")))
            .expect("the compositor's control socket")
    }

    /// The bytes the focused pane's program reads while `send` runs: the
    /// program (`keys.sh`) puts its terminal in raw mode, prints
    /// `setup` (modes it asks for), then reads exactly `n` bytes into a
    /// file, which this reads back. Bounded: `n` bytes, then it exits.
    fn bytes_read(&self, setup: &str, n: usize, send: impl FnOnce()) -> Vec<u8> {
        self.bytes_read_then(setup, "", n, send)
    }

    /// [`Smoke::bytes_read`], with `restore` printed after the read too
    /// (leaving the alternate screen, say).
    fn bytes_read_then(&self, setup: &str, restore: &str, n: usize, send: impl FnOnce()) -> Vec<u8> {
        static RUNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let token = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.write_home("keys.sh", KEYS_SH.as_bytes());
        let got = self.root.join("h").join("k.bin");
        let _ = std::fs::remove_file(&got);
        self.type_text(&format!("sh keys.sh {n} {token} '{setup}' '{restore}'\n"));
        let ready = format!("READY-{token}");
        self.until(&ready, |s| focused(s).is_some_and(|p| shows_line(p, &ready)));
        send();
        wait_until(WAIT, &format!("the program to read {n} bytes"), || {
            if got.exists() {
                return Ok(());
            }
            let partial = std::fs::read(self.root.join("h").join("k.tmp")).unwrap_or_default();
            Err(Seen(format!("it read only {partial:02x?}")))
        });
        let done = format!("DONE-{token}");
        // Then the shell's prompt after it: nothing scrolls under the next step.
        self.until(&done, |s| {
            focused(s).is_some_and(|p| {
                let rows = screen_rows(p);
                rows.iter().position(|r| *r == done).is_some_and(|at| rows[at + 1..].iter().any(|r| r == "$"))
            })
        });
        std::fs::read(&got).unwrap()
    }

    /// Start the app (again), and wait for its socket.
    fn launch(&mut self) {
        let log = std::fs::OpenOptions::new().create(true).append(true).open(self.root.join("app.log")).unwrap();
        let child = Command::new(&self.binary)
            .env_clear()
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .expect("starting yori-app");
        std::fs::write(self.root.join("app.pid"), child.id().to_string()).unwrap();
        self.app = Some(child);
        wait_until(APP_START, "yori-app's socket to answer", || {
            if UnixStream::connect(self.socket()).is_ok() {
                return Ok(());
            }
            if let Some(status) = self.app.as_mut().and_then(|c| c.try_wait().ok().flatten()) {
                panic!("yori-app exited ({status}) before its socket answered; its log:\n{}", self.log());
            }
            Err(Seen(format!("its log:\n{}", self.log())))
        });
    }

    /// Start the app again while this check's own runs, as a person opening
    /// it a second time does: that start's process.
    #[cfg(not(target_os = "macos"))]
    fn start_again(&self) -> Child {
        let log = std::fs::File::create(self.root.join("again.log")).unwrap();
        Command::new(&self.binary)
            .env_clear()
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .expect("starting yori-app again")
    }

    fn socket(&self) -> PathBuf {
        self.app_home.join("app.sock")
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.root.join("app.log")).unwrap_or_default()
    }

    /// One request and its reply (the automation socket's client, shared
    /// with the scenario harness's app people: `crates/automation`).
    fn ask(&self, request: Value) -> Value {
        AppSocket::new(self.socket()).ask(&request).unwrap_or_else(|e| panic!("asking the app {request}: {e}"))
    }

    fn state(&self) -> Value {
        let s = self.ask(json!({"cmd": "state"}));
        assert_eq!(s["ok"], true, "{s}");
        s
    }

    /// The state with every drawn row's style runs.
    fn styled_state(&self) -> Value {
        let s = self.ask(json!({"cmd": "state", "styles": true}));
        assert_eq!(s["ok"], true, "{s}");
        s
    }

    /// Write `name` in the shell's home folder (where its terminals start).
    fn write_home(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.root.join("h").join(name), bytes).unwrap();
    }

    /// The app's CPU time so far, in clock ticks (user and system; on the
    /// Mac, hundredths of a second, as `ps` says it).
    fn cpu_ticks(&self) -> u64 {
        let pid = self.app.as_ref().expect("the app runs").id();
        if !cfg!(target_os = "linux") {
            return ps(pid, "time").as_deref().map(hundredths).unwrap_or(0);
        }
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        let fields: Vec<&str> = stat.rsplit(')').next().unwrap_or("").split_whitespace().collect();
        fields.get(11).and_then(|u| u.parse::<u64>().ok()).unwrap_or(0)
            + fields.get(12).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0)
    }

    /// Wait until the state passes `check`; the state then.
    fn until(&self, what: &str, check: impl Fn(&Value) -> bool) -> Value {
        self.until_within(WAIT, what, check)
    }

    /// Wait, at most `within`, until the state passes `check`; the state then.
    fn until_within(&self, within: Duration, what: &str, check: impl Fn(&Value) -> bool) -> Value {
        wait_until(within, what, || {
            let s = self.state();
            if check(&s) { Ok(s) } else { Err(Seen(format!("the app showed:\n{}", summary(&s)))) }
        })
    }

    /// Wait, at most [`SETTLE_WAIT`], until the window has settled: no
    /// frame asked for and not drawn yet, no timer of its own to wake it,
    /// no answer still to come to a read it started by itself (a git
    /// read, a look at what's installed, a listing: each draws when it
    /// comes, which on a busy machine was after two quiet looks,
    /// 2026-11-13) (`perf.frame_wanted`, `perf.wakes_in_ms`,
    /// `perf.reads_pending`; client.md, Idle), and no frame drawn between
    /// two looks in a row. What it was drawing has
    /// been drawn, however slow the machine, and nothing more will be
    /// unless something happens. The state then, for a check that then
    /// counts the frames of a quiet time ([`Smoke::drawn_since`]), in place
    /// of a sleep that hopes the last frames have passed.
    fn until_settled(&self) -> Value {
        let started = Instant::now();
        let frames = |s: &Value| s["perf"]["frames"].as_u64().unwrap();
        let idle = |s: &Value| {
            s["perf"]["frame_wanted"] == false && s["perf"]["wakes_in_ms"].is_null() && s["perf"]["reads_pending"] == 0
        };
        let mut last = self.state();
        loop {
            std::thread::sleep(Duration::from_millis(25));
            let s = self.state();
            if idle(&last) && idle(&s) && frames(&s) == frames(&last) {
                return s;
            }
            if started.elapsed() > SETTLE_WAIT {
                panic!(
                    "the window never settled in {SETTLE_WAIT:?} (perf {}); the app showed:\n{}",
                    s["perf"],
                    summary(&s)
                );
            }
            last = s;
        }
    }

    /// Wait until every frame the window was asked for has been drawn
    /// (`perf.frame_wanted`): what an input just changed (a hover, a
    /// tooltip) is on screen, for a shot or a look at what is drawn.
    fn until_drawn(&self) -> Value {
        self.until("the frames asked for drawn", |s| s["perf"]["frame_wanted"] == false)
    }

    /// The frames drawn since the state `settled` ([`Smoke::until_settled`]),
    /// once `quiet` has passed, and how often a machine's row changed
    /// meanwhile (`perf.machine_changes`: its state, or a round trip that
    /// really moved, which a busy machine's scheduling does on loopback). Each
    /// change draws a frame; nothing else may: the window had settled, and
    /// nothing else happened. A frame drawn only because the window was
    /// uncovered isn't counted: checks share a display, and another's window
    /// over this one is not this app's doing.
    fn drawn_since(&self, settled: &Value, quiet: Duration, what: &str) -> (u64, u64) {
        std::thread::sleep(quiet);
        let s = self.state();
        let count = |s: &Value, k: &str| s["perf"][k].as_u64().unwrap();
        let before = count(settled, "frames");
        let uncovered = s["perf"]["frame_causes"].as_array().unwrap().iter().filter(|drawn| {
            let why = drawn["why"].as_array().unwrap();
            // One nothing is said to have asked for counts.
            let only_uncovered = !why.is_empty() && why.iter().all(|why| why == "the window shown again");
            only_uncovered && drawn["frame"].as_u64().unwrap() > before
        });
        let drawn = count(&s, "frames") - before - uncovered.count() as u64;
        let changes = count(&s, "machine_changes") - count(settled, "machine_changes");
        assert!(
            drawn <= changes,
            "{what}: {drawn} frames drawn, but only {changes} machine changes told (perf {})",
            s["perf"]
        );
        (drawn, changes)
    }

    /// Hand the focused pane to `name` (`drive.hand-over`), once the app
    /// has heard them watching it as someone who may drive: their
    /// attaching reaches the app in its own time.
    fn hand_over(&self, name: &str) {
        self.until(&format!("{name} watching the focused pane, and may drive"), |s| {
            focused(s).is_some_and(|p| {
                p["bar"]["members"]
                    .as_array()
                    .is_some_and(|m| m.iter().any(|m| m["name"] == name && m["role"] != "viewer"))
            })
        });
        let r = self.try_run("drive.hand-over", &[name]);
        assert_eq!(r["ok"], true, "{r}");
    }

    /// Run a command by id; it must succeed.
    fn run(&self, id: &str) {
        let r = self.ask(json!({"cmd": "do", "command": id}));
        assert_eq!(r["ok"], true, "`do {id}`: {r}");
    }

    /// Run a command by id; what it said.
    fn try_run(&self, id: &str, args: &[&str]) -> Value {
        self.ask(json!({"cmd": "do", "command": id, "args": args}))
    }

    fn input(&self, events: Value) {
        let r = self.ask(json!({"cmd": "input", "events": events}));
        assert_eq!(r["ok"], true, "input {events}: {r}");
    }

    fn type_text(&self, text: &str) {
        self.input(json!([{"type": "text", "text": text}]));
    }

    fn key(&self, key: &str) {
        self.input(json!([{"type": "key", "key": key}]));
    }

    /// The first terminal running, at a prompt: the daemon may be starting.
    fn until_ready(&self) -> Value {
        self.until_within(DAEMON_START, "a running terminal at a prompt", |s| {
            s["daemon"]["state"] == "connected" && focused(s).is_some_and(|p| p["state"] == "running" && shows(p, "$"))
        })
    }

    /// Another client of this machine's daemon (it is running by now).
    fn client(&mut self) -> std::sync::Arc<Client> {
        if self.client.is_none() {
            let mut options = Options::new(&self.home);
            options.name = Some("cli".into());
            options.yori = Some(yori());
            options.env = Some(self.env.iter().map(|(k, v)| (k.into(), v.into())).collect());
            let client =
                self.runtime.block_on(async { tokio::time::timeout(WAIT, Client::connect_with(options)).await });
            self.client = Some(std::sync::Arc::new(
                client.expect("the other client connected in time").expect("the other client connected"),
            ));
        }
        self.client.clone().unwrap()
    }

    /// Start a terminal from the other client: a session of its own.
    fn start_elsewhere(&mut self, size: Size) -> TerminalId {
        let what =
            StartTerminal { session: None, folder: None, command: None, size, keep: Some(false), conversation: None };
        let client = self.client();
        let started = self.runtime.block_on(async { tokio::time::timeout(WAIT, client.start(what)).await });
        started.expect("started in time").expect("started").terminal
    }

    /// Prove `terminal` still runs, asking the daemon, not the app: the
    /// other client attaches, drives it and sees its shell answer, then
    /// the daemon's list (read afresh) has it running.
    fn still_runs(&mut self, terminal: &str) {
        let client = self.client();
        let id = TerminalId::new(terminal);
        let ran = self.runtime.block_on(async {
            tokio::time::timeout(WAIT, async {
                let mut a = client.attach(&id, Size::new(80, 24)).await.map_err(|e| format!("attaching: {e}"))?;
                a.take().map_err(|e| format!("taking: {e}"))?;
                let mut screen = yori_vt::Screen::new(80, 24).unwrap();
                let mut typed = false;
                while let Some(event) = a.next().await {
                    match event {
                        yori_client::Event::Size { cols, rows } => screen.resize(cols, rows).unwrap(),
                        yori_client::Event::Redraw(b) | yori_client::Event::Output(b) => screen.feed(&b),
                        yori_client::Event::Driver(Some(m)) if m.is_you && !typed => {
                            a.input(&b"echo still-$((20+22))\n"[..]).map_err(|e| format!("typing: {e}"))?;
                            typed = true;
                        }
                        yori_client::Event::Exited(code) => return Err(format!("it exited ({code:?})")),
                        yori_client::Event::Lost => return Err("it was lost".to_string()),
                        _ => {}
                    }
                    if screen.rows().iter().any(|r| r == "still-42") {
                        let sessions = client.sessions().await.map_err(|e| format!("listing: {e}"))?.now();
                        let listed =
                            sessions.iter().flat_map(|s| &s.terminals).find(|t| t.id == id).map(|t| t.state.clone());
                        return match listed {
                            Some(yori_client::TerminalState::Running) => Ok(()),
                            other => Err(format!("the daemon lists it as {other:?}")),
                        };
                    }
                }
                Err("its attachment ended".to_string())
            })
            .await
        });
        match ran {
            Ok(Ok(())) => {}
            Ok(Err(why)) => panic!("{terminal} doesn't run any more: {why}"),
            Err(_) => panic!("timed out after {WAIT:?} proving {terminal} still runs"),
        }
    }

    /// The daemon's own list no longer has `terminal` (ended and removed).
    fn gone(&mut self, terminal: &str) {
        let client = self.client();
        let id = TerminalId::new(terminal);
        let gone = self.runtime.block_on(async {
            tokio::time::timeout(WAIT, async {
                loop {
                    let sessions = client.sessions().await.map_err(|e| format!("listing: {e}"))?.now();
                    if !sessions.iter().flat_map(|s| &s.terminals).any(|t| t.id == id) {
                        return Ok::<(), String>(());
                    }
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
            })
            .await
        });
        match gone {
            Ok(Ok(())) => {}
            Ok(Err(why)) => panic!("couldn't tell whether {terminal} is gone: {why}"),
            Err(_) => panic!("{terminal} still listed after {WAIT:?}"),
        }
    }

    /// Another client watches `terminal` until the attachment is dropped.
    fn watch(&mut self, terminal: &str) -> yori_client::Attachment {
        let client = self.client();
        let id = TerminalId::new(terminal);
        self.runtime
            .block_on(async { tokio::time::timeout(WAIT, client.attach(&id, Size::new(80, 24))).await })
            .expect("attached in time")
            .expect("attached")
    }

    /// The pid of the daemon holding this home's lock, if one runs.
    fn daemon(&self) -> Option<u32> {
        let pid: u32 = std::fs::read_to_string(self.home.join("daemon.lock")).ok()?.trim().parse().ok()?;
        command_line(pid)?.contains("daemon").then_some(pid)
    }

    /// Every daemon process of this home, whoever started it (Linux: each
    /// process running `yori daemon` whose environment names this home;
    /// one that isn't dumpable, as a daemon holding its key isn't, has an
    /// environment only root reads: it is this home's if `/proc/locks`
    /// says it holds the `flock` on this home's `daemon.lock`, read without
    /// ever taking the lock, so a daemon starting is never made to fail).
    #[cfg(target_os = "linux")]
    fn daemons(&self) -> Vec<u32> {
        use std::os::unix::fs::MetadataExt as _;
        let home = format!("YORI_HOME={}", self.home.display());
        let inode = std::fs::metadata(self.home.join("daemon.lock")).map(|m| m.ino()).ok();
        let locks = std::fs::read_to_string("/proc/locks").unwrap_or_default();
        // The pid this home's lock names (an inode alone is unique only per
        // filesystem), holding a flock on a file of that inode.
        let named =
            std::fs::read_to_string(self.home.join("daemon.lock")).ok().and_then(|p| p.trim().parse::<u32>().ok());
        let holds_the_lock = |pid: u32| {
            let Some(inode) = inode.filter(|_| named == Some(pid)) else { return false };
            let (pid, inode) = (pid.to_string(), format!(":{inode}"));
            locks.lines().any(|l| {
                let f: Vec<&str> = l.split_whitespace().collect();
                f.len() > 5 && f[1] == "FLOCK" && f[4] == pid && f[5].ends_with(&inode)
            })
        };
        let mut found = Vec::new();
        for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
            let Ok(args) = std::fs::read(format!("/proc/{pid}/cmdline")) else { continue };
            if args.split(|&b| b == 0).nth(1) != Some(&b"daemon"[..]) {
                continue;
            }
            match std::fs::read(format!("/proc/{pid}/environ")) {
                Ok(env) if env.split(|&b| b == 0).any(|v| v == home.as_bytes()) => found.push(pid),
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && holds_the_lock(pid) => found.push(pid),
                _ => {}
            }
        }
        found
    }

    /// Run the install recipe as `just install` does
    /// in this check's environment, as a trial install into its own
    /// folders (a scratch HOME and YORI_HOME make it
    /// a trial, which names every place, none of them a default): `bin/`,
    /// `data/` (Linux) or `Applications/` (the Mac), with its own
    /// `YORI_HOME` and `YORI_APP_HOME`; this build's `yori` and app given
    /// (`YORI_INSTALL_FROM`, `YORI_INSTALL_APP_FROM`) instead of release
    /// builds. What it printed; it must succeed.
    fn install(&self) -> String {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/install.sh");
        let out = self.root.join("install.out");
        let mut child = Command::new("/bin/bash")
            .arg(script)
            .arg(self.root.join("bin"))
            .env_clear()
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .env("YORI_INSTALL_FROM", yori())
            .env("YORI_INSTALL_APP_FROM", env!("CARGO_BIN_EXE_yori-app"))
            .env("XDG_DATA_HOME", self.root.join("data"))
            .env("YORI_APPS_DIR", self.root.join("Applications"))
            .stdin(Stdio::null())
            .stdout(std::fs::File::create(&out).unwrap())
            .stderr(std::fs::File::options().append(true).open(&out).unwrap())
            .spawn()
            .expect("running the install recipe");
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if started.elapsed() > 6 * WAIT {
                let _ = child.kill();
                let _ = child.wait();
                panic!("the install didn't finish within {:?}:\n{}", 6 * WAIT, std::fs::read_to_string(&out).unwrap());
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let said = std::fs::read_to_string(&out).unwrap();
        assert!(status.success(), "the install failed ({status}):\n{said}");
        said
    }

    /// Quit the app as closing its window does, and wait for it to exit.
    fn quit(&mut self) {
        let r = self.ask(json!({"cmd": "quit"}));
        assert_eq!(r["ok"], true, "{r}");
        let mut child = self.app.take().expect("the app runs");
        let status =
            wait_until(PROCESS_WAIT, "yori-app to exit after quitting", || child.try_wait().unwrap().ok_or(()));
        assert!(status.success(), "yori-app exited with {status}; its log:\n{}", self.log());
    }

    /// Quit, apply `edit` to every window `window-state.json` keeps (the front
    /// window's size and sidebar as format 2 has them, and each window's
    /// own in format 3), and launch again, so each window
    /// opens as edited. Returns the file as the app wrote it.
    fn relaunch_with_windows(&mut self, edit: impl Fn(&mut Value)) -> Value {
        self.quit();
        let path = self.app_home.join("window-state.json");
        let written: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut layout = written.clone();
        edit(&mut layout["window"]);
        for window in layout["windows"].as_array_mut().into_iter().flatten() {
            edit(window);
        }
        std::fs::write(&path, layout.to_string()).unwrap();
        self.launch();
        written
    }

    /// A shot of the window, written where the check's failure report goes.
    fn shot(&self, label: &str) -> Option<PathBuf> {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("app-smoke");
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join(format!("{}-{label}-{}.png", self.name, std::process::id()));
        let r = self.ask(json!({"cmd": "shot", "path": path}));
        (r["ok"] == true).then_some(path)
    }
}

/// Another scratch machine a check's app dials: a
/// home of its own in a scratch folder of its own, called `name` in its
/// `config.toml`, its daemon listening on loopback only and never on a
/// LAN; it lets the check's machine in as one of its owners, and the
/// check's machine dials it at that loopback address (as pairing leaves
/// them, `yori trust add` and `yori machines add`). Its own watchdog stops
/// its daemon and holders and removes its folders when it is dropped, or
/// if the test process dies.
struct Peer {
    name: String,
    home: PathBuf,
    /// The check's environment, with this machine's home.
    env: Vec<(String, String)>,
    /// Its device key, as `yori key` writes it.
    key: String,
    /// Its fingerprint, 16 hex digits (the app's id for it).
    fingerprint: String,
    watchdog: Option<Child>,
    runtime: tokio::runtime::Runtime,
    client: Option<std::sync::Arc<Client>>,
    /// The port its daemon listens on, kept across its restarts, once
    /// [`Peer::listening`] has read the one the OS picked.
    port: OnceLock<u16>,
}

/// The checks that run on the real timers: `idle` measures the CPU an idle
/// app takes, which its keepalives and looks at each
/// machine set (a keepalive every 5 s, a look every 2.5 s); on the short
/// timers (every second, every half) it took 0.8% of a core, past the
/// 0.5% budget.
const REAL_TIMERS: &[&str] = &["idle"];

impl Peer {
    /// Run `yori` there; what it printed. It must succeed.
    fn yori(&self, args: &[&str]) -> String {
        run_yori(&self.env(), args)
    }

    /// The environment everything it starts gets: the check's, with this
    /// machine's home, on a port the OS picks until it keeps one.
    fn env(&self) -> Vec<(String, String)> {
        let pinned = self.port.get().is_some();
        self.env.iter().filter(|(k, _)| !(pinned && k == ANY_PORT_VAR)).cloned().collect()
    }

    /// Its daemon's pid.
    fn daemon(&self) -> u32 {
        std::fs::read_to_string(self.home.join("daemon.lock")).unwrap().trim().parse().unwrap()
    }

    /// Its holders' pids.
    fn holders(&self) -> Vec<u32> {
        holder_pids(&self.home)
    }

    /// Where its daemon listens, once it does (loopback only). The first
    /// time, its port (the OS's pick) is kept in its `config.toml`, so it
    /// listens there again when it starts again.
    fn listening(&self) -> String {
        let at = listening(&self.env(), &self.name);
        if self.port.get().is_none() {
            let port: u16 = at.rsplit(':').next().and_then(|p| p.parse().ok()).expect("a port");
            let config = self.home.join("config.toml");
            let was = std::fs::read_to_string(&config).unwrap();
            let kept = was.replacen("[network]\n", &format!("[network]\nport = {port}\n"), 1);
            assert_ne!(kept, was, "{}'s config.toml has its [network] table", self.name);
            std::fs::write(&config, kept).unwrap();
            let _ = self.port.set(port);
        }
        at
    }

    /// Send its daemon `signal` (this check started it).
    fn signal(&self, signal: i32) {
        // SAFETY: a plain kill(2) of the daemon this check started.
        assert_eq!(unsafe { libc::kill(self.daemon() as i32, signal) }, 0, "signalling {}'s daemon", self.name);
    }

    /// Stop its daemon (as a service manager would) and wait until it has
    /// gone; its holders keep its terminals.
    fn stop(&mut self) {
        self.client = None;
        let pid = self.daemon();
        self.signal(libc::SIGTERM);
        wait_until(
            PROCESS_WAIT,
            &format!("{}'s daemon to stop", self.name),
            || if runs(pid) { Err(pid) } else { Ok(()) },
        );
    }

    /// Start its daemon again (it listens where it did: its port is kept).
    fn start(&self) {
        self.yori(&["key"]);
    }

    /// A client of its daemon: Bob, at it.
    fn client(&mut self) -> std::sync::Arc<Client> {
        if self.client.is_none() {
            let mut options = Options::new(&self.home);
            options.name = Some("bob".into());
            options.yori = Some(yori());
            options.env = Some(self.env().into_iter().map(|(k, v)| (k.into(), v.into())).collect());
            let client =
                self.runtime.block_on(async { tokio::time::timeout(WAIT, Client::connect_with(options)).await });
            self.client = Some(std::sync::Arc::new(client.expect("connected in time").expect("connected")));
        }
        self.client.clone().unwrap()
    }

    /// Start `command` (the shell when `None`) in a new session there.
    fn start_terminal(&mut self, command: Option<&[&str]>, keep: bool) -> yori_client::Started {
        let what = StartTerminal {
            session: None,
            folder: None,
            command: command.map(|c| c.iter().map(|a| a.to_string()).collect()),
            size: Size::new(80, 24),
            keep: Some(keep),
            conversation: None,
        };
        let client = self.client();
        let started = self.runtime.block_on(async { tokio::time::timeout(WAIT, client.start(what)).await });
        started.expect("started in time").expect("started")
    }

    /// Bob watches `terminal` (attached until the attachment is dropped).
    fn watch(&mut self, terminal: &TerminalId) -> yori_client::Attachment {
        let client = self.client();
        let attached = self
            .runtime
            .block_on(async { tokio::time::timeout(WAIT, client.attach(terminal, Size::new(80, 24))).await });
        attached.expect("attached in time").expect("attached")
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        self.client = None;
        if let Some(mut watchdog) = self.watchdog.take() {
            drop(watchdog.stdin.take());
            let _ = watchdog.wait();
        }
    }
}

/// Run this build's `yori` with `env` (at most a minute); what it printed.
/// It must succeed.
fn run_yori(env: &[(String, String)], args: &[&str]) -> String {
    let mut child = Command::new(yori())
        .args(args)
        .env_clear()
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("running yori");
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > 6 * WAIT {
            let _ = child.kill();
            panic!("`yori {}` didn't finish", args.join(" "));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let out = child.wait_with_output().unwrap();
    let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "`yori {}` failed ({}): {stdout}{stderr}", args.join(" "), out.status);
    stdout.into_owned()
}

/// Where the daemon of the home `env` names listens, once it does: on
/// loopback only (`yori net`), waiting at most [`WAIT`].
fn listening(env: &[(String, String)], name: &str) -> String {
    let at = wait_until(WAIT, &format!("{name} to listen"), || {
        let net: Value = serde_json::from_str(&run_yori(env, &["net", "--json"])).unwrap();
        match net["listening"].as_array().and_then(|l| l.first()).and_then(|a| a.as_str()) {
            Some(at) => Ok(at.to_string()),
            None => Err(net),
        }
    });
    assert!(at.starts_with("127.0.0.1:"), "{name} listens on {at}: loopback only");
    at
}

/// The pids of `home`'s holders that run: each socket in its `holders/`
/// folder is named by its holder's pid.
fn holder_pids(home: &Path) -> Vec<u32> {
    std::fs::read_dir(home.join("holders"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".sock")?.parse().ok())
        .filter(|pid| runs(*pid))
        .collect()
}

impl Smoke {
    /// `yori` here, in this check's home.
    fn yori(&self, args: &[&str]) -> String {
        run_yori(&self.env, args)
    }

    /// A new scratch machine called `name` that this check's machine dials
    /// (its daemon started first); the app lists it once it reads its
    /// machines (at launch, or on gaining focus). Its index in `peers`.
    fn add_peer(&mut self, name: &str) -> usize {
        let peer = self.new_peer(name);
        // It lets this machine in, as one of its owners; once it trusts a
        // key it listens, at an address this machine then dials.
        let ours: Value = serde_json::from_str(&self.yori(&["key", "--json"])).unwrap();
        peer.yori(&["trust", "add", "--device", ours["key"].as_str().unwrap(), "--name", "laptop"]);
        let at = peer.listening();
        self.yori(&["machines", "add", name, &at, "--key", &peer.key]);
        self.peers.push(peer);
        self.peers.len() - 1
    }

    /// A new scratch machine called `name` that knows nothing of this one
    /// yet (no trust either way), with its key made; its daemon listens
    /// on loopback only, once it trusts a key or opens a pairing window.
    fn new_peer(&self, name: &str) -> Peer {
        let mut template = *b"/tmp/yori-XXXXXX\0";
        // SAFETY: a writable NUL-terminated template that outlives the call.
        let made = unsafe { libc::mkdtemp(template.as_mut_ptr().cast()) };
        assert!(!made.is_null(), "mkdtemp: {}", std::io::Error::last_os_error());
        let root = PathBuf::from(std::str::from_utf8(&template[..template.len() - 1]).unwrap());
        let home = root.join("home");
        std::fs::create_dir_all(&home).unwrap();
        // Loopback only, never a LAN, on a port the OS
        // picks the first time it listens, kept from then on
        // (`Peer::listening`).
        let config = format!("name = {name:?}\n[network]\nlan = false\nlisten = [\"127.0.0.1\"]\n");
        std::fs::write(home.join("config.toml"), config).unwrap();
        let builds = Path::new(env!("CARGO_TARGET_TMPDIR")).join(root.file_name().unwrap());
        std::fs::create_dir_all(&builds).unwrap();
        std::os::unix::fs::symlink(&builds, home.join("builds")).unwrap();
        let watchdog = Command::new("/bin/sh")
            .args(["-c", WATCHDOG, "watchdog"])
            .arg(&root)
            .arg(&home)
            .arg(&builds)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("starting a peer's watchdog");
        let env: Vec<(String, String)> = self
            .env
            .iter()
            .map(
                |(k, v)| {
                    if k == "YORI_HOME" { (k.clone(), home.display().to_string()) } else { (k.clone(), v.clone()) }
                },
            )
            .collect();
        let key: Value = serde_json::from_str(&run_yori(&env, &["key", "--json"])).unwrap();
        Peer {
            name: name.to_string(),
            home,
            env,
            key: key["key"].as_str().unwrap().to_string(),
            fingerprint: key["fingerprint"].as_str().unwrap().replace(' ', ""),
            watchdog: Some(watchdog),
            runtime: tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap(),
            client: None,
            port: OnceLock::new(),
        }
    }

    /// The sidebar's row for machine `name`.
    fn machine_row(s: &Value, name: &str) -> Option<Value> {
        s["sidebar"]["machines"].as_array()?.iter().find(|m| m["name"] == name).cloned()
    }

    /// A machine row's (or rail item's) point to hover: over its icon, 14
    /// px in, clear of its name's star and its buttons.
    fn machine_point(rect: &Value) -> (f64, f64) {
        let (x, y, w, h) = rect_of(rect);
        (x + 14f64.min(w / 2.0), y + h / 2.0)
    }

    /// Hover a machine's row (or rail item), once a frame has drawn it.
    fn hover_rect(&self, rect: &Value) {
        let (x, y) = Smoke::machine_point(rect);
        self.input(json!([{"type": "pointer", "action": "move", "x": x, "y": y}]));
        self.until_drawn();
    }

    /// The label (its tooltip) of what is under a machine row's point, from
    /// `state`'s buttons.
    fn machine_label(&self, rect: &Value) -> String {
        let (x, y) = Smoke::machine_point(rect);
        let s = self.state();
        let under = |b: &&Value| {
            let (bx, by, bw, bh) = rect_of(&b["rect"]);
            (bx..=bx + bw).contains(&x) && (by..=by + bh).contains(&y)
        };
        let buttons = s["buttons"].as_array().cloned().unwrap_or_default();
        buttons.iter().filter(under).filter_map(|b| b["label"].as_str()).next_back().unwrap_or_default().to_string()
    }

    /// Wait until the sidebar says machine `name` is `state`; its row.
    fn until_machine(&self, name: &str, state: &str, within: Duration) -> Value {
        wait_until(within, &format!("{name} to be {state}"), || {
            let s = self.state();
            Smoke::machine_row(&s, name).filter(|m| m["state"] == state).ok_or_else(|| s["sidebar"]["machines"].clone())
        })
    }

    /// Click the middle of `r`.
    fn click_rect(&self, r: &Value) {
        let (x, y, w, h) = rect(r);
        self.input(json!([{"type": "pointer", "action": "click", "x": x + w / 2.0, "y": y + h / 2.0}]));
    }

    /// Click the button labelled `label` (or the first whose label starts so).
    fn click_button(&self, label: &str) {
        let s = self.state();
        let b = yori_automation::state::button(&s, label)
            .unwrap_or_else(|| panic!("no {label:?} to click: {:?}", yori_automation::state::labels(&s)))
            .clone();
        self.click_rect(&b["rect"]);
    }

    /// Keep a shot of the window for a pull request, as the
    /// `shots` check does: `smoke-<check>-<label>.png` in the folder
    /// `YORI_SMOKE_SHOTS` names; nothing without it.
    fn keep_shot(&self, label: &str) {
        let Some(dir) = std::env::var_os("YORI_SMOKE_SHOTS").map(PathBuf::from) else { return };
        // The pointer away from everything, so no tooltip is in the shot.
        let s = self.state();
        let (w, h) = (s["window"]["width"].as_f64().unwrap(), s["window"]["height"].as_f64().unwrap());
        self.input(json!([{"type": "pointer", "action": "move", "x": w - 4.0, "y": h - 4.0}]));
        std::thread::sleep(Duration::from_millis(100));
        self.keep_shot_as(&dir, "smoke", label);
    }

    /// As [`Smoke::keep_shot`], under `topic`, the pointer left where it
    /// is (a tooltip it shows is in the shot): `<topic>-<check>-<label>.png`.
    fn keep_task_shot(&self, topic: &str, label: &str) {
        let Some(dir) = std::env::var_os("YORI_SMOKE_SHOTS").map(PathBuf::from) else { return };
        self.keep_shot_as(&dir, topic, label);
    }

    fn keep_shot_as(&self, dir: &Path, topic: &str, label: &str) {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join(format!("{topic}-{}-{label}.png", self.name));
        let r = self.ask(json!({"cmd": "shot", "path": path}));
        assert_eq!(r["ok"], true, "{r}");
        eprintln!("{}: kept {}", self.name, path.display());
    }
}

impl Drop for Smoke {
    fn drop(&mut self) {
        if std::thread::panicking() {
            if self.app.is_some() && UnixStream::connect(self.socket()).is_ok() {
                match self.shot("failed") {
                    Some(path) => eprintln!("{}: the window when it failed: {}", self.name, path.display()),
                    None => eprintln!("{}: couldn't take a shot of the window", self.name),
                }
            }
            let log = self.log();
            let tail: Vec<&str> = log.lines().rev().take(30).collect::<Vec<_>>().into_iter().rev().collect();
            eprintln!("{}: yori-app's log:\n{}", self.name, tail.join("\n"));
        }
        self.client = None;
        if let Some(mut app) = self.app.take() {
            if UnixStream::connect(self.socket()).is_ok() {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.ask(json!({"cmd": "quit"}))));
            }
            let started = Instant::now();
            while app.try_wait().ok().flatten().is_none() && started.elapsed() < WAIT {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = app.kill();
            let _ = app.wait();
        }
        self.stop_fcitx();
        if let Some((x, display)) = self.own_x.take() {
            stop_own_x11(x, &display, &self.root);
        }
        // Each other machine's daemon and holders, and its folders.
        self.peers.clear();
        // The watchdog stops the daemon and holders of this home and
        // removes its folders, once its input closes.
        if let Some(mut watchdog) = self.watchdog.take() {
            drop(watchdog.stdin.take());
            let _ = watchdog.wait();
        }
        let _ = (&self.builds, &self.home);
    }
}

/// What `ps` says of process `pid` in its column `field`, or `None` if it
/// isn't running (Linux and macOS alike).
fn ps(pid: u32, field: &str) -> Option<String> {
    let out = Command::new("ps")
        .args(["-ww", "-o", &format!("{field}="), "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let said = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !said.is_empty()).then_some(said)
}

/// Process `pid`'s command line, its arguments joined by spaces.
fn command_line(pid: u32) -> Option<String> {
    if cfg!(target_os = "linux") {
        let args = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        return Some(String::from_utf8_lossy(&args).replace('\0', " "));
    }
    ps(pid, "command")
}

/// Whether process `pid` runs (exists and isn't a zombie).
fn runs(pid: u32) -> bool {
    ps(pid, "stat").is_some_and(|s| !s.starts_with('Z'))
}

/// `ps`'s CPU time (`[[dd-]hh:]mm:ss[.cc]`) in hundredths of a second.
fn hundredths(time: &str) -> u64 {
    let (days, rest) = time.split_once('-').map_or((0, time), |(d, r)| (d.parse().unwrap_or(0), r));
    let mut parts: Vec<&str> = rest.split(':').collect();
    let seconds: f64 = parts.pop().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let n = |s: &&str| s.parse::<u64>().unwrap_or(0);
    let (hours, minutes) = match parts.as_slice() {
        [m] => (0, n(m)),
        [h, m] => (n(h), n(m)),
        _ => (0, 0),
    };
    ((days * 24 + hours) * 60 + minutes) * 6000 + (seconds * 100.0).round() as u64
}

#[test]
fn ps_times_are_read_in_hundredths() {
    assert_eq!(hundredths("0:00.12"), 12);
    assert_eq!(hundredths("1:02.50"), 6250);
    assert_eq!(hundredths("01:00:01"), 360_100);
    assert_eq!(hundredths("2-00:00:00"), 2 * 24 * 360_000);
}

/// The rows a pane last drew (its frame, cropped as drawn).
fn drawn(p: &Value) -> Vec<String> {
    p["drawn"]["rows"]
        .as_array()
        .map(|r| r.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// Whether a pane last drew a row that is exactly `text`.
fn drew_line(p: &Value, text: &str) -> bool {
    drawn(p).iter().any(|r| r == text)
}

/// The style runs of the row a pane drew that starts with `start`.
fn runs_of<'a>(p: &'a Value, start: &str) -> Vec<&'a Value> {
    let rows = drawn(p);
    let Some(i) = rows.iter().position(|r| r.starts_with(start)) else { return Vec::new() };
    p["drawn"]["runs"][i].as_array().map(|r| r.iter().collect()).unwrap_or_default()
}

/// The run of `runs` whose text is `text`.
fn run<'a>(runs: &[&'a Value], text: &str) -> &'a Value {
    runs.iter().find(|r| r["text"].as_str().is_some_and(|t| t.trim() == text)).copied().unwrap_or_else(|| {
        panic!("no run {text:?} in {}", Value::from(runs.iter().map(|r| (*r).clone()).collect::<Vec<_>>()))
    })
}

fn attrs(run: &Value) -> Vec<&str> {
    run["attrs"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default()
}

/// A PNG's pixels: width, height and RGBA.
fn pixels(path: &Path) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

/// `#RRGGBB` as bytes.
fn rgb(hex: &str) -> [u8; 3] {
    let h = hex.trim_start_matches('#');
    let at = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap();
    [at(0), at(2), at(4)]
}

/// The colour in the middle of cell `(col, row)` of pane `p` in a shot of
/// the window at `scale`.
fn cell_colour(shot: &(u32, u32, Vec<u8>), s: &Value, p: &Value, col: usize, row: usize) -> [u8; 3] {
    let t = rect(&p["terminal_rect"]);
    let (cw, ch) = (s["cell"]["width"].as_f64().unwrap(), s["cell"]["height"].as_f64().unwrap());
    let scale = s["window"]["scale"].as_f64().unwrap_or(1.0);
    let x = ((t.0 + (col as f64 + 0.5) * cw) * scale) as usize;
    let y = ((t.1 + (row as f64 + 0.5) * ch) * scale) as usize;
    let i = (y * shot.0 as usize + x) * 4;
    [shot.2[i], shot.2[i + 1], shot.2[i + 2]]
}

/// The test screen: every style, the colours, wide characters, emoji,
/// characters from fallback fonts, box drawing and blocks.
const TEST_SCREEN: &str = concat!(
    "\x1b[2J\x1b[H",
    "Styles: plain \x1b[1mbold\x1b[m \x1b[3mitalic\x1b[m \x1b[1;3mbold-italic\x1b[m \x1b[2mfaint\x1b[m ",
    "\x1b[7minverse\x1b[m \x1b[9mstrike\x1b[m \x1b[53moverline\x1b[m \x1b[8mhidden\x1b[m\r\n",
    "Underlines: \x1b[4msingle\x1b[m \x1b[21mdouble\x1b[m \x1b[4:3;58;2;255;107;107mcurly\x1b[m ",
    "\x1b[4:4mdotted\x1b[m \x1b[4:5mdashed\x1b[m \x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\\r\n",
    "Colours: \x1b[41m red \x1b[42m green \x1b[43m yellow \x1b[44m blue \x1b[45m magenta \x1b[46m cyan \x1b[m ",
    "\x1b[31mred\x1b[32m green\x1b[33m yellow\x1b[34m blue\x1b[35m magenta\x1b[36m cyan\x1b[90m grey\x1b[m\r\n",
    "Truecolour: \x1b[48;2;242;169;59m amber \x1b[38;2;90;169;255mblue text\x1b[m\r\n",
    "Wide: \u{65E5}\u{672C}\u{8A9E} \u{4E2D}\u{6587} \u{D55C}\u{AD6D}\u{C5B4}|\r\n",
    "Emoji: \u{1F600} \u{1F389} \u{1F44D}\u{1F3FD} \u{2764}\u{FE0F}|\r\n",
    "Symbols: \u{265E} \u{2318} \u{2200}\u{2202}\u{2208} \u{2605}|\r\n",
    "Box: \u{250C}\u{2500}\u{252C}\u{2500}\u{2510} \u{2554}\u{2550}\u{2557} \u{256D}\u{2500}\u{256E} ",
    "\u{2591}\u{2592}\u{2593}\u{2588} \u{28FF}\u{283F} \u{E0B0}\u{E0B2}\r\n",
    "     \u{2514}\u{2500}\u{2534}\u{2500}\u{2518} \u{255A}\u{2550}\u{255D} \u{2570}\u{2500}\u{256F}\r\n",
);

/// Render: colours and every style reach `state` and a `shot`; a wide
/// character and an emoji take two cells; characters the bundled font
/// lacks come from the installed fonts.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn render() {
    let app = Smoke::new("render");
    app.until_ready();
    app.write_home("screen.txt", TEST_SCREEN.as_bytes());
    app.type_text("clear; cat screen.txt\n");
    let s = app.until("the test screen drawn", |s| {
        focused(s).is_some_and(|p| drawn(p).iter().any(|r| r.starts_with("     \u{2514}")))
    });
    let p = focused(&s).unwrap();
    assert_eq!(s["fonts"]["mono"], "JetBrains Mono", "the bundled font");
    // Manrope is the interface's default.
    assert_eq!(s["fonts"]["ui"], "Manrope");

    let s = app.styled_state();
    let p = pane(&s, p["id"].as_str().unwrap()).unwrap();
    let styles = runs_of(p, "Styles:");
    assert_eq!(attrs(run(&styles, "bold")), ["bold"]);
    assert_eq!(attrs(run(&styles, "italic")), ["italic"]);
    assert_eq!(attrs(run(&styles, "bold-italic")), ["bold", "italic"]);
    assert_eq!(attrs(run(&styles, "faint")), ["faint"]);
    assert_eq!(attrs(run(&styles, "inverse")), ["inverse"]);
    assert_eq!(attrs(run(&styles, "strike")), ["strikethrough"]);
    assert_eq!(attrs(run(&styles, "overline")), ["overline"]);
    assert_eq!(attrs(run(&styles, "hidden")), ["invisible"]);
    let lines = runs_of(p, "Underlines:");
    assert_eq!(run(&lines, "single")["underline"], "single");
    assert_eq!(run(&lines, "double")["underline"], "double");
    assert_eq!(run(&lines, "curly")["underline"], "curly");
    assert_eq!(run(&lines, "curly")["underline_color"], "#FF6B6B");
    assert_eq!(run(&lines, "dotted")["underline"], "dotted");
    assert_eq!(run(&lines, "dashed")["underline"], "dashed");
    assert_eq!(attrs(run(&lines, "link")), ["hyperlink"]);
    // The theme's palette (Yori Dark's red and green) and true colour.
    let colours = runs_of(p, "Colours:");
    assert_eq!(run(&colours, "red")["bg"], "#FF6B6B");
    assert_eq!(run(&colours, "green")["bg"], "#4CC38A");
    assert_eq!(runs_of(p, "Truecolour:").iter().find(|r| r["text"] == " amber ").unwrap()["bg"], "#F2A93B");
    // Wide characters and emoji take two cells each.
    let wide = runs_of(p, "Wide:");
    let cjk = wide.iter().find(|r| r["text"].as_str().is_some_and(|t| t.contains('\u{65E5}'))).unwrap();
    let text = cjk["text"].as_str().unwrap();
    let cells: usize = text.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum();
    assert_eq!(cjk["cells"].as_u64().unwrap() as usize, cells, "{cjk}");
    let row = drawn(p).into_iter().find(|r| r.starts_with("Emoji:")).unwrap();
    assert_eq!(row, "Emoji: \u{1F600} \u{1F389} \u{1F44D}\u{1F3FD} \u{2764}\u{FE0F}|");
    // Fallback: every character the bundled font lacks comes from an
    // installed font that has it, colour emoji included, unless none does.
    // Left out while the fonts thread works out the installed fonts'
    // coverage, then the fallback glyphs.
    let id = p["id"].as_str().unwrap().to_string();
    let s = app.until("the fallback fonts settled", |s| {
        s["fonts"]["uncovered"].as_array().is_some_and(|u| !u.is_empty())
            || pane(s, &id).is_some_and(|p| {
                let fonts = p["drawn"]["fonts"].as_array().unwrap();
                p["drawn"]["missing"] == 0 && fonts.iter().any(|font| font != "JetBrains Mono")
            })
    });
    let p = pane(&s, &id).unwrap();
    let uncovered: Vec<&str> = s["fonts"]["uncovered"].as_array().unwrap().iter().filter_map(|c| c.as_str()).collect();
    let fonts: Vec<&str> = p["drawn"]["fonts"].as_array().unwrap().iter().filter_map(|f| f.as_str()).collect();
    if uncovered.is_empty() {
        assert_eq!(p["drawn"]["missing"], 0, "no missing-glyph boxes: {fonts:?}");
        assert!(fonts.iter().any(|f| *f != "JetBrains Mono"), "a fallback font drew something: {fonts:?}");
    } else {
        eprintln!("render: no installed font has {uncovered:?}; fonts used {fonts:?}");
    }
    if s["fonts"]["fallbacks"].as_array().unwrap().iter().any(|f| f.as_str().is_some_and(|f| f.contains("Emoji"))) {
        assert!(fonts.iter().any(|f| f.contains("Emoji")), "emoji from the colour font: {fonts:?}");
    }

    // The shot shows the same: the red background where the run is, the
    // amber one, and box drawing in the text colour.
    let dir = std::env::var_os("YORI_SMOKE_SHOTS").map(PathBuf::from);
    let path = match &dir {
        Some(d) => d.join("render.png"),
        None => Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("render-{}.png", std::process::id())),
    };
    let r = app.ask(json!({"cmd": "shot", "path": path}));
    assert_eq!(r["ok"], true, "{r}");
    let shot = pixels(&path);
    if dir.is_none() {
        let _ = std::fs::remove_file(&path);
    }
    let rows = drawn(p);
    let y = rows.iter().position(|r| r.starts_with("Colours:")).unwrap();
    let x = rows[y].find(" red ").unwrap() + 1;
    assert_eq!(cell_colour(&shot, &s, p, x, y), [0xFF, 0x6B, 0x6B], "the red background in the shot");
    let y = rows.iter().position(|r| r.starts_with("Truecolour:")).unwrap();
    assert_eq!(
        cell_colour(&shot, &s, p, "Truecolour: ".len(), y),
        [242, 169, 59],
        "the amber background's first, blank cell"
    );
    // The full block fills its cell in the text colour.
    let y = rows.iter().position(|r| r.starts_with("Box:")).unwrap();
    let x = rows[y].chars().position(|c| c == '\u{2588}').unwrap();
    let text = rgb(s["theme"]["look"]["foreground"].as_str().unwrap());
    assert_eq!(cell_colour(&shot, &s, p, x, y), text, "the block in the theme's text colour");
    // Only rows that changed are shaped: a frame drawn with nothing new
    // shapes nothing. A frame first (the window gaining focus draws one),
    // then another with nothing changed.
    let frames = app.state()["perf"]["frames"].as_u64().unwrap();
    app.input(json!([{"type": "focus", "focused": true}]));
    let s = app.until("a frame", |s| s["perf"]["frames"].as_u64().is_some_and(|n| n > frames));
    let (frames, before) = (s["perf"]["frames"].as_u64().unwrap(), s["perf"]["rows_shaped_total"].as_u64().unwrap());
    app.input(json!([{"type": "focus", "focused": false}]));
    let s = app.until("another frame", |s| s["perf"]["frames"].as_u64().is_some_and(|n| n > frames));
    assert_eq!(s["perf"]["rows_shaped_total"].as_u64().unwrap(), before, "rows shaped with nothing changed");
    assert_eq!(s["perf"]["rows_shaped"], 0);

    // A program's own colours on their own (OSC 11, 12): drawn, with no row changing.
    let id = p["id"].as_str().unwrap().to_string();
    app.type_text("printf '\\033]11;#402020\\007\\033]12;#00ff00\\007'\n");
    let s = app.until("the new background drawn", |s| {
        pane(s, &id).is_some_and(|p| p["drawn"]["colors"]["background"] == "#402020")
    });
    assert_eq!(pane(&s, &id).unwrap()["drawn"]["colors"]["cursor"], "#00FF00");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("render-osc-{}.png", std::process::id()));
    let r = app.ask(json!({"cmd": "shot", "path": path}));
    assert_eq!(r["ok"], true, "{r}");
    let shot = pixels(&path);
    let _ = std::fs::remove_file(&path);
    let p = pane(&s, &id).unwrap();
    let cols = p["cells"]["cols"].as_u64().unwrap() as usize;
    assert_eq!(cell_colour(&shot, &s, p, cols - 1, 0), [0x40, 0x20, 0x20], "the program's background in the shot");

    // 1024 characters no font has: boxes at once, the window never stalls.
    let pua: String = (0xF0000..0xF0400).filter_map(char::from_u32).collect();
    app.write_home("pua.txt", pua.as_bytes());
    app.type_text("cat pua.txt; echo; echo pua-$((1+1))\n");
    app.until("the window carrying on", |s| pane(s, &id).is_some_and(|p| drew_line(p, "pua-2")));
}

/// Synchronized output (mode 2026): while a program holds the frame the
/// pane keeps showing the frame from before, so no torn frame is drawn;
/// a hold that doesn't end is let go after 1 s.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn sync() {
    let app = Smoke::new("sync");
    let id = app.until_ready()["focus"].as_str().unwrap().to_string();
    app.write_home(
        "sync.sh",
        b"printf '\\033[2J\\033[H'; echo before; sleep 0.5\n\
          printf '\\033[?2026h\\033[2J\\033[Hpar'; sleep 0.1; printf 'tial'; sleep 0.5\n\
          printf ' and complete\\n\\033[?2026l'\n",
    );
    app.type_text("sh sync.sh\n");
    app.until("the frame before the hold", |s| pane(s, &id).is_some_and(|p| drew_line(p, "before")));
    let mut held = false;
    let started = Instant::now();
    loop {
        let s = app.state();
        let p = pane(&s, &id).unwrap();
        let rows = drawn(p);
        held |= p["drawn"]["held"] == true && rows.iter().any(|r| r == "before");
        assert!(
            !rows.iter().any(|r| r.starts_with("par") && !r.ends_with("complete")),
            "a torn frame was drawn: {rows:?}"
        );
        if rows.iter().any(|r| r == "partial and complete") {
            break;
        }
        assert!(started.elapsed() < WAIT, "the frame after the hold never came: {rows:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(held, "the pane drew the held frame while the program held it");

    // A hold the program never ends: drawn anyway after a second.
    app.type_text("printf '\\033[?2026hstuck\\n'\n");
    let started = Instant::now();
    let s = app.until("the stuck output drawn", |s| pane(s, &id).is_some_and(|p| drew_line(p, "stuck")));
    assert!(started.elapsed() >= Duration::from_millis(900), "drawn before the hold's limit");
    assert_eq!(pane(&s, &id).unwrap()["drawn"]["held"], false);
}

/// Idle: with nothing changing, no frame is drawn and the app uses no CPU
/// (the budget is the Mac's, Linux's reported), with
/// three other machines connected and an agent idle on
/// studio.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn idle() {
    // With YORI_SMOKE_MEASURE set, the idle budget's measurement: 10
    // terminals at shell prompts, 5 panes shown, the window focused, the
    // cursor steady, over 60 s. Otherwise a short one, as a check. With no
    // other check beside it: their load moves its machines' round trips.
    let _alone = Alone::take();
    let measure = std::env::var_os("YORI_SMOKE_MEASURE").is_some();
    let mut app = if measure {
        Smoke::build("idle", Some("cursor_blink = false\n"), (1440.0, 900.0), &[], false, false)
    } else {
        Smoke::unlaunched("idle")
    };
    // With three other machines connected: each kept
    // client costs a keepalive each way, and no frame.
    let studio = app.add_peer("studio");
    for name in ["build", "lab"] {
        app.add_peer(name);
    }
    app.launch();
    app.until_ready();
    for name in ["studio", "build", "lab"] {
        app.until_machine(name, "direct", WAIT);
    }
    // An agent idle on studio: its status is in studio's
    // listing, so the app hears it, and nothing more while it doesn't
    // change. The stand-in reports idle once it is answered, then waits.
    let fake = app.root.join("yori-fake-agent");
    std::fs::write(&fake, agents::STAND_IN).unwrap();
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let fake = fake.display().to_string();
    let on_studio = app.peers[studio].start_terminal(Some(&[fake.as_str(), "status"]), false);
    app.until("studio's agent listed as idle", |s| {
        agents::section(s).iter().any(|a| a["terminal"] == on_studio.terminal.as_str() && a["group"] == "idle")
    });
    let all_at_prompts = |n: usize| {
        move |s: &Value| {
            let panes = s["panes"].as_array().map(|a| a.len()).unwrap_or(0);
            panes == n && s["panes"].as_array().unwrap().iter().all(|p| p["state"] == "running" && shows(p, "$"))
        }
    };
    if measure {
        for tab in 0..2 {
            if tab == 1 {
                app.key("cmd-t");
            }
            for (i, split) in
                ["pane.split-right", "pane.split-down", "pane.split-right", "pane.split-down"].iter().enumerate()
            {
                app.until("the last pane at a prompt", all_at_prompts(tab * 5 + i + 1));
                app.run(split);
            }
        }
        app.until("ten terminals at prompts", all_at_prompts(10));
        app.run("tab.select-1");
        app.input(json!([{"type": "focus", "focused": true}]));
    } else {
        app.run("pane.split-right");
        app.until("two panes at a prompt", all_at_prompts(2));
    }
    // Once the last frames have passed (the layout's write, the machines'
    // first round trips), however long a busy machine takes to draw them,
    // and the window has no timer left to wake it (client.md, Idle).
    let settled = app.until_settled();
    // Long enough for each machine's client to send several keepalives
    // (every 5 s) and hear several round trips.
    let seconds = if measure { 60 } else { 16 };
    let pressure = cpu_pressure();
    let ticks = app.cpu_ticks();
    // No frame while idle, but for each machine's row that
    // really changed (`drawn_since`): on loopback that is a round trip a
    // busy machine's scheduling moved by 2 ms and a tenth, drawn as it should
    // be; with nothing else running, none.
    std::thread::sleep(Duration::from_secs(seconds));
    // The ticks before the state is asked for again: answering it is the
    // check's own work, not the app's while idle.
    let ticks_after = app.cpu_ticks();
    let (frames, changes) = app.drawn_since(&settled, Duration::ZERO, "idle");
    assert_eq!(app.state()["window"]["pictures"]["animation_wakes"], 0);
    let pressure = cpu_pressure().zip(pressure).map(|(after, before)| (after - before) as f64 / 1e4 / seconds as f64);
    let s = app.state();
    let hz = 100.0; // USER_HZ on Linux
    let cpu = (ticks_after - ticks) as f64 / hz / seconds as f64 * 100.0;
    let shown = shown(&s).len();
    eprintln!(
        "{}",
        json!({"check": "idle", "machines_connected": 3, "agents_idle": 1, "frames": frames, "machine_changes": changes, "cpu_percent": cpu, "seconds": seconds, "panes_shown": shown, "focused": s["window"]["focused"], "cpu_pressure_percent": pressure})
    );
    // The idle budget, under 0.5% of a core, on the Mac and on Linux alike
    // (three machines' clients measure about 0.25% on the dev server's VM
    // over 60 s, so it has room for noise). A clock tick is 0.01 s, so a
    // couple of ticks over any span pass too. It is the idle app's: a
    // frame drawn for a row that changed is work for that change, which a
    // busy machine causes, so the budget is judged only over a span with
    // none (a quiet machine's, every run on one); otherwise it is said.
    if changes == 0 {
        assert!(cpu < 0.5 || ticks_after - ticks <= 2, "CPU while idle: {cpu:.2}% of a core (under 0.5%)");
    } else {
        eprintln!("idle: {changes} machine changes drawn ({frames} frames): {cpu:.2}% of a core said, not judged");
    }
}

/// How long, in microseconds, some task on this machine has waited for a
/// CPU since it started (`/proc/pressure/cpu`, Linux only): how busy the
/// machine was over a check, for its report.
fn cpu_pressure() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/pressure/cpu").ok()?;
    let some = text.lines().find(|l| l.starts_with("some "))?;
    some.split_whitespace().find_map(|f| f.strip_prefix("total="))?.parse().ok()
}

/// Types: every key's echo is drawn; keypress-to-frame recorded (200 keys
/// through `/bin/cat`).
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn types() {
    let app = Smoke::new("types");
    let id = app.until_ready()["focus"].as_str().unwrap().to_string();
    app.type_text("clear; exec /bin/cat\n");
    // The terminal's screen cleared: `clear` has run, so a key typed from
    // now on is echoed after the clearing, never wiped by it. Its screen,
    // not the frame last drawn: that may still be the blank one from before
    // the prompt came, which would pass before the shell has even read the
    // line.
    app.until("the screen cleared", |s| {
        pane(s, &id).is_some_and(|p| {
            let rows = screen_rows(p);
            !rows.is_empty() && rows.iter().all(|r| r.is_empty())
        })
    });
    // Then `cat` itself reading: a line it says back, so on the screen
    // twice (the terminal's echo, then `cat`'s). The keys below reach it,
    // echoed by the terminal as they come.
    app.type_text("ready\n");
    app.until("cat running", |s| {
        pane(s, &id).is_some_and(|p| screen_rows(p).iter().map(String::as_str).take(2).eq(["ready", "ready"]))
    });
    let keys = "abcdefghijklmnopqrstuvwxy".repeat(8);
    // 10 to 22 ms apart, so the keys land all through the display's refresh.
    for (i, c) in keys.chars().enumerate() {
        app.type_text(&c.to_string());
        std::thread::sleep(Duration::from_millis(10 + (i as u64 * 7) % 13));
    }
    let s = app.until("every key's echo drawn", |s| {
        pane(s, &id).is_some_and(|p| drawn(p).concat().contains(&keys))
            && s["perf"]["key_ms"]["keys"].as_u64().is_some_and(|n| n >= 200)
    });
    eprintln!("{}", json!({"check": "types", "key_ms": s["perf"]["key_ms"], "frame_ms": s["perf"]["frame_ms"]}));
    assert!(s["perf"]["key_ms"]["p50"].as_f64().unwrap() > 0.0);
}

/// Flood: a fixed 50 MB written once by one pane's program, drawn at
/// most once a display refresh; typing in another pane meanwhile (a check
/// without a budget, numbers reported). After it, nothing more is drawn.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn flood() {
    let app = Smoke::new("flood");
    let first = app.until_ready()["focus"].as_str().unwrap().to_string();
    app.write_home(
        "flood.sh",
        // The cut may end inside an escape sequence: ESC ends it first.
        b"yes \"$(printf '\\033[32mINFO\\033[m  GET  /v1/sessions/42  200  \\033[2m12ms\\033[m  user=42 trace=7f3a9c')\" \
          | head -c 52428800; printf '\\033[m\\r\\n'; echo flood-done\n",
    );
    app.run("pane.split-right");
    let s = app.until("a second pane at a prompt", |s| {
        shown(s).len() == 2 && focused(s).is_some_and(|p| p["id"] != first.as_str() && shows(p, "$"))
    });
    let second = s["focus"].as_str().unwrap().to_string();
    app.key("cmd-[");
    app.until("the first pane focused", |s| s["focus"] == first.as_str());
    let (frames, started) = (app.state()["perf"]["frames"].as_u64().unwrap(), Instant::now());
    app.type_text("clear; sh flood.sh\n");
    app.key("cmd-]");
    let mut typed = String::new();
    let mut done = None;
    while started.elapsed() < Duration::from_secs(60) {
        if typed.len() < 100 {
            app.type_text("x");
            typed.push('x');
        }
        std::thread::sleep(Duration::from_millis(20));
        let s = app.state();
        if pane(&s, &first).is_some_and(|p| drew_line(p, "flood-done")) && typed.len() >= 100 {
            done = Some(s);
            break;
        }
    }
    let s = done.unwrap_or_else(|| panic!("the flood didn't finish within 60 s"));
    let took = started.elapsed().as_secs_f64();
    let frames = s["perf"]["frames"].as_u64().unwrap() - frames;
    eprintln!(
        "{}",
        json!({"check": "flood", "seconds": took, "frames": frames, "frames_per_s": frames as f64 / took,
               "frame_ms": s["perf"]["frame_ms"], "key_ms": s["perf"]["key_ms"], "refresh_ms": s["perf"]["refresh_ms"],
               "rows_shaped_total": s["perf"]["rows_shaped_total"], "atlas": s["perf"]["atlas"]})
    );
    // At most one frame a refresh, besides each key's echo drawn at once.
    let refreshes = took * 1000.0 / s["perf"]["refresh_ms"].as_f64().unwrap();
    assert!(frames as f64 <= refreshes + typed.len() as f64 + 2.0, "{frames} frames in {refreshes:.0} refreshes");
    app.until("the other pane's keys drawn", |s| pane(s, &second).is_some_and(|p| drawn(p).concat().contains(&typed)));
    // After the flood, once its last frames have been drawn (and nothing
    // more is asked for), nothing more is.
    let settled = app.until_settled();
    app.drawn_since(&settled, Duration::from_secs(1), "after the flood");
}

/// Resize: dragging a divider for 2 s reflows both driving panes every
/// frame, at most one resize sent each a frame.
///
/// What `torn_frames` proves: every frame of the drag drew each driving
/// pane from a screen already at that pane's size, so no frame showed one
/// stretched or at a size it hadn't reflowed to. The screen is resized
/// with the pane, so this holds by construction unless something moves
/// it off the pane's size: the daemon's late word on an earlier size
/// during the drag (which the pane now ignores), or a regression to
/// resizing only once the daemon confirms (turned down: a drag would show
/// the old size until each round trip).
/// The check also sees the screens' text survive the reflow.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn resize() {
    let app = Smoke::new("resize");
    let first = app.until_ready()["focus"].as_str().unwrap().to_string();
    app.type_text("seq 1 40\n");
    app.run("pane.split-right");
    let s = app.until("two driving panes", |s| {
        shown(s).len() == 2 && shown(s).iter().all(|p| p["driving"] == true && shows(p, "$"))
    });
    let a = rect(&pane(&s, &first).unwrap()["rect"]);
    let (x, y) = (a.0 + a.2 + 3.0, a.1 + a.3 / 2.0);
    let (frames, resizes) = (s["perf"]["frames"].as_u64().unwrap(), s["perf"]["resizes_sent"].as_u64().unwrap());
    app.input(json!([{"type": "pointer", "action": "down", "x": x, "y": y}]));
    let started = Instant::now();
    let mut i = 0;
    while started.elapsed() < Duration::from_secs(2) {
        let dx = ((i as f64) * 0.25).sin() * 200.0;
        app.input(json!([{"type": "pointer", "action": "move", "x": x + dx, "y": y}]));
        i += 1;
        std::thread::sleep(Duration::from_millis(8));
    }
    app.input(json!([{"type": "pointer", "action": "up", "x": x, "y": y}]));
    let s = app.until("both panes at their own size", |s| {
        shown(s).iter().all(|p| p["size"] == p["cells"] && p["drawn"]["size"] == p["cells"])
    });
    let frames = s["perf"]["frames"].as_u64().unwrap() - frames;
    let resizes = s["perf"]["resizes_sent"].as_u64().unwrap() - resizes;
    eprintln!(
        "{}",
        json!({"check": "resize", "moves": i, "frames": frames, "resizes": resizes, "torn_frames": s["perf"]["torn_frames"]})
    );
    assert_eq!(s["perf"]["torn_frames"], 0, "frames drawn at a size the screen wasn't at");
    assert!(resizes <= 2 * (frames + 1), "{resizes} resizes in {frames} frames");
    assert!(resizes > 2, "the daemon heard the drag: {resizes}");
    // The text reflowed with it, not lost.
    app.until("the first pane's lines drawn after the drag", |s| pane(s, &first).is_some_and(|p| drew_line(p, "40")));
}

/// Scroll: the wheel scrolls the pane's own view; output doesn't move it;
/// a key sent brings it back.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn scroll() {
    let app = Smoke::new("scroll");
    let id = app.until_ready()["focus"].as_str().unwrap().to_string();
    app.type_text("seq 1 300; sleep 1; echo later\n");
    let s = app.until("300 lines", |s| pane(s, &id).is_some_and(|p| drew_line(p, "300")));
    let p = pane(&s, &id).unwrap();
    let r = rect(&p["rect"]);
    let (x, y) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    app.input(json!([{"type": "scroll", "x": x, "y": y, "rows": -100}]));
    let s = app.until("the view scrolled up", |s| {
        pane(s, &id).is_some_and(|p| p["scroll"]["at_bottom"] == false && !drew_line(p, "300"))
    });
    let rows = drawn(pane(&s, &id).unwrap());
    // Output comes while scrolled up: the view stays where it is.
    app.until("the later output", |s| pane(s, &id).is_some_and(|p| shows_line(p, "later")));
    let s = app.state();
    assert_eq!(drawn(pane(&s, &id).unwrap()), rows, "output moved the view");
    // A key sent: back to the live screen.
    app.type_text("x");
    app.until("back at the bottom", |s| {
        pane(s, &id).is_some_and(|p| p["scroll"]["at_bottom"] == true && drew_line(p, "later"))
    });
}

/// A state rect's x, y, width and height; NaN for one not drawn.
fn rect_of(v: &Value) -> (f64, f64, f64, f64) {
    let f = |k: &str| v[k].as_f64().unwrap_or(f64::NAN);
    (f("x"), f("y"), f("width"), f("height"))
}

fn rect(v: &Value) -> (f64, f64, f64, f64) {
    (v["x"].as_f64().unwrap(), v["y"].as_f64().unwrap(), v["width"].as_f64().unwrap(), v["height"].as_f64().unwrap())
}

/// The program icon's chip on the bar of pane `p` (a state pane), as
/// `ui/panebar.rs` draws it in Yori Dark: inside the card's 1 px border,
/// 10 px in, 24 px, centred in the 40 px bar (design README, Pane bar).
fn bar_chip(p: &Value) -> (f64, f64, f64, f64) {
    let (bar, chip) = (40.0, 24.0);
    let r = rect(&p["rect"]);
    (r.0 + 1.0 + 10.0, r.1 + 1.0 + (bar - chip) / 2.0, chip, chip)
}

/// The centre of the state dot on the bar of pane `p`: 8 px after the
/// program's chip, 8 px across, level with it.
fn bar_dot(p: &Value) -> (f64, f64) {
    let c = bar_chip(p);
    (c.0 + c.2 + 8.0 + 4.0, c.1 + c.3 / 2.0)
}

/// Wait until `window-state.json` keeps this device's own tabs of `session` (a
/// solo session's) as `done` wants them, each tab its id
/// and its panes' terminals: what it kept then.
fn until_kept(
    app: &Smoke,
    session: &str,
    done: impl Fn(&[(String, Vec<String>)]) -> bool,
) -> Vec<(String, Vec<String>)> {
    fn terminals(node: &Value, out: &mut Vec<String>) {
        if let Some(t) = node["pane"]["terminal"].as_str() {
            out.push(t.to_string());
        }
        for side in ["first", "second"] {
            if !node["split"][side].is_null() {
                terminals(&node["split"][side], out);
            }
        }
    }
    let path = app.app_home.join("window-state.json");
    wait_until(WAIT, &format!("window-state.json to keep {session}'s tabs so"), || {
        let saved: Value =
            std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let kept: Vec<(String, Vec<String>)> = saved["layouts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|l| l["session"] == session)
            .flat_map(|l| l["tabs"].as_array().cloned().unwrap_or_default())
            .map(|t| {
                let mut out = Vec::new();
                terminals(&t["root"], &mut out);
                (t["id"].as_str().unwrap_or_default().to_string(), out)
            })
            .collect();
        if done(&kept) { Ok(kept) } else { Err(Seen(format!("{kept:?}\n{saved}"))) }
    })
}

/// The machine keeps no tabs of `session` (`id`): it is solo, its tabs
/// this device's own.
fn machine_keeps_no_tabs_of(app: &mut Smoke, session: &str) {
    let client = app.client();
    let listed = app.runtime.block_on(async {
        let list = client.sessions().await.expect("the list");
        list.now().into_iter().find(|x| x.id.as_str() == session).expect("the session")
    });
    assert!(!listed.shared, "solo: {listed:?}");
    assert!(listed.structure.tabs.is_empty(), "its machine keeps no tabs of it: {:?}", listed.structure);
}

/// Machines: the sidebar lists this machine
/// and every machine it dials, in the order added, each with its state,
/// forced through scratch machines stopped and started: "direct", "not
/// answering" (its daemon stopped with SIGSTOP), back, "offline" (its
/// daemon stopped), back, "doesn't trust this machine" (its trust taken
/// back) with "Remove…", which closes its pane (lab refused this home, so
/// no connection to it is left to close); studio forgotten with
/// `yori machines rm` while the window stays focused: its row goes, its
/// pane stays, detached, saying why, and its daemon lists nothing from
/// this machine. Sessions show under their machine with the
/// others in them as initials, or their state in words (exited, lost
/// (kept), unreachable). The star moves where ⌘N starts a session, and a
/// starred machine not answering starts nothing. With `YORI_SMOKE_SHOTS`
/// naming a folder it keeps a shot of each state there for the pull request.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn machines() {
    let mut app = Smoke::unlaunched("machines");
    let studio = app.add_peer("studio");
    let build = app.add_peer("build");
    let lab = app.add_peer("lab");
    // Someone at studio watches a session there: "B" on its row. Bob is a
    // member of it by a key code, another person (studio's own socket is
    // one of its owners, as this home is: you, D26).
    let api = app.peers[studio].start_terminal(None, false);
    let bob = app.add_member_of(studio, "bob", &api.session, yori_client::Role::Editor);
    let _bob = app.peers[bob].watch_on("studio", &api.terminal, true);
    // On lab: one that exited, and one kept (it comes back when lab next starts).
    app.peers[lab].start_terminal(Some(&["/bin/sh", "-c", "exit 3"]), false);
    app.peers[lab].start_terminal(None, true);
    app.launch();
    app.until_ready();

    // This machine, then the others as they were added, each direct.
    for name in ["studio", "build", "lab"] {
        app.until_machine(name, "direct", WAIT);
    }
    let s = app.until("studio's session with Bob in it, and lab's exited", |s| {
        let rows = s["sidebar"]["sessions"].as_array().cloned().unwrap_or_default();
        rows.iter().any(|r| r["members"].as_array().is_some_and(|m| m.iter().any(|m| m["initial"] == "B")))
            && rows.iter().any(|r| r["state"] == "exited" && r["meta"] == "exited")
    });
    let names: Vec<&str> =
        s["sidebar"]["machines"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap()).collect();
    assert_eq!(names[1..], ["studio", "build", "lab"], "{names:?}");
    assert_eq!(s["sidebar"]["machines"][0]["state"], "local");
    let row = Smoke::machine_row(&s, "studio").unwrap();
    assert_eq!(row["id"], app.peers[studio].fingerprint.as_str());
    // Reached directly: just its dot; its round trip is in its tooltip.
    assert_eq!(row["meta"], "", "{row}");
    assert_eq!(row["state"], "direct");
    let detail = row["detail"].as_str().unwrap();
    assert!(detail.ends_with(" ms"), "{detail}");
    assert_eq!(s["sidebar"]["machines"][0]["label"], "This machine");
    assert_eq!(row["starred"], false);
    assert!(s["sidebar"]["machines"][0]["starred"] == true, "this machine is starred by default");
    app.keep_shot("direct");
    // Hovered: its round trip and version, nothing else; this
    // machine's, its real name and version.
    app.hover_rect(&row["rect"]);
    let tip = app.machine_label(&row["rect"]);
    assert!(tip.contains(" ms") && !tip.contains("studio") && !tip.contains("key"), "{tip}");
    app.keep_task_shot("smoke", "hover-direct");
    let local = s["sidebar"]["machines"][0].clone();
    app.hover_rect(&local["rect"]);
    let tip = app.machine_label(&local["rect"]);
    assert!(tip.starts_with(local["name"].as_str().unwrap()) && !tip.contains("key"), "{tip}");
    app.keep_task_shot("smoke", "hover-this-machine");

    // Opening studio's session from its row: a pane on studio.
    let rows = s["sidebar"]["sessions"].as_array().unwrap();
    let api_row = rows.iter().find(|r| r["id"] == api.session.as_str()).unwrap();
    assert_eq!(api_row["machine"], app.peers[studio].fingerprint.as_str());
    app.click_rect(&api_row["rect"]);
    app.until("studio's terminal in a pane", |s| {
        focused(s).is_some_and(|p| p["terminal"] == api.terminal.as_str() && p["state"] == "running")
    });

    // Starring build: ⌘N starts a session there.
    app.click_button("Star build");
    app.until("build starred", |s| Smoke::machine_row(s, "build").is_some_and(|m| m["starred"] == true));
    app.run("session.new");
    let build_id = app.peers[build].fingerprint.clone();
    app.until("a session on build, in a pane", |s| {
        focused(s).is_some_and(|p| p["machine"] == build_id.as_str() && p["state"] == "running")
            && s["sidebar"]["sessions"].as_array().is_some_and(|r| r.iter().any(|r| r["machine"] == build_id.as_str()))
    });

    // Build stops answering: its row says so, its pane says why, and ⌘N
    // there starts nothing.
    app.peers[build].signal(libc::SIGSTOP);
    app.until_machine("build", "not-answering", Duration::from_secs(20));
    app.until("build's pane says it isn't answering", |s| {
        focused(s).is_some_and(|p| p["note"] == "build isn't answering")
    });
    let r = app.try_run("session.new", &[]);
    assert_eq!(r["error"], "build isn't answering", "{r}");
    app.until("its sessions dimmed", |s| {
        s["sidebar"]["sessions"]
            .as_array()
            .is_some_and(|r| r.iter().filter(|r| r["machine"] == build_id.as_str()).all(|r| r["dimmed"] == true))
    });
    app.keep_shot("not-answering");
    // And back: nothing is said, the note goes.
    app.peers[build].signal(libc::SIGCONT);
    app.until_machine("build", "direct", Duration::from_secs(20));
    app.until("build's pane live again", |s| focused(s).is_some_and(|p| p["note"].is_null()));

    // Lab's kept terminal is lost (its holder gone): it comes back when
    // lab next starts; beside it, the one that exited.
    for pid in app.peers[lab].holders() {
        // SAFETY: a plain kill(2) of a holder of a machine this check started.
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    }
    app.until("lab's kept session lost (kept)", |s| {
        s["sidebar"]["sessions"]
            .as_array()
            .is_some_and(|r| r.iter().any(|r| r["meta"] == "lost (kept): comes back when lab next starts"))
    });
    app.keep_shot("session-rows");

    // Build's daemon stops: offline, then back once it's started again.
    app.peers[build].stop();
    // (A daemon stopped may not close its connections: then it is not
    // answering at 10 s, and offline once the connection's idle timeout,
    // 30 s, has passed and a dial, of up to 10 s, has failed.)
    let row = app.until_machine("build", "offline", Duration::from_secs(60));
    assert_eq!(row["meta"], "offline · seen just now", "{row}");
    app.keep_shot("offline");
    // Its hover: its daemon stopped,
    // nothing answers, so just the last version known, no error.
    app.hover_rect(&row["rect"]);
    let tip = app.machine_label(&row["rect"]);
    assert!(tip.starts_with('v') && !tip.contains(" · "), "{tip}");
    app.keep_task_shot("smoke", "hover-offline");
    app.peers[build].start();
    app.until_machine("build", "direct", Duration::from_secs(40));

    // Studio forgotten at the command line while the window stays focused:
    // within a second its row goes and its pane stays, detached, saying why,
    // keeping its screen; within 2 s studio's daemon lists no connection from
    // this machine.
    let ours: Value = serde_json::from_str(&app.yori(&["key", "--json"])).unwrap();
    let ours = ours["fingerprint"].as_str().unwrap().to_string();
    let from_us = |peer: &Peer| -> bool {
        let net: Value = serde_json::from_str(&peer.yori(&["net", "--json"])).unwrap();
        net["connections"].as_array().is_some_and(|c| c.iter().any(|c| c["fingerprint"] == ours.as_str()))
    };
    assert!(from_us(&app.peers[studio]), "the app has a pane on studio: it is connected");
    app.yori(&["machines", "rm", "studio", "--yes"]);
    // One clock from the removal (its answer) for all three bounds. The
    // app promises a second here and 2 s there (S-095 times them);
    // this check tells the app's own doing apart from waiting for
    // anything slow (a reading of the list, the connection's 30 s idle
    // timeout) with room for a busy machine: 5 s here, 15 s there, each
    // time said.
    let removed = Instant::now();
    let left = |bound: u64| (removed + Duration::from_secs(bound)).saturating_duration_since(Instant::now());
    let studio_pane = |s: &Value| -> Option<Value> {
        s["panes"].as_array()?.iter().find(|p| p["terminal"] == api.terminal.as_str()).cloned()
    };
    app.until_within(left(5), "studio gone from the sidebar", |s| Smoke::machine_row(s, "studio").is_none());
    let s = app.until_within(left(5), "studio's pane detached, saying why", |s| {
        studio_pane(s).is_some_and(|p| p["state"] == "detached" && p["note"] == "detached: studio was removed")
    });
    let here = removed.elapsed();
    assert!(
        s["tabs"].as_array().unwrap().iter().any(|t| t["group"]["label"].as_str().unwrap_or("").ends_with(" · studio"))
    );
    let within = Duration::from_secs(15).saturating_sub(removed.elapsed());
    wait_until(within, "studio to list no connection from this machine", || {
        if from_us(&app.peers[studio]) { Err(removed.elapsed()) } else { Ok(()) }
    });
    eprintln!("machines: studio removed here {here:?} and there {:?} after its removal", removed.elapsed());
    app.keep_shot("forgotten");

    // Lab, with a pane open on it, no longer trusts this machine (it still
    // trusts another, so it listens and refuses): its row says so, with
    // "Remove…", which asks, and closes its pane.
    let open = app.peers[lab].start_terminal(None, false);
    let row = app.until("lab's new session listed", |s| {
        s["sidebar"]["sessions"].as_array().is_some_and(|r| r.iter().any(|r| r["id"] == open.session.as_str()))
    });
    let rows = row["sidebar"]["sessions"].as_array().unwrap();
    app.click_rect(&rows.iter().find(|r| r["id"] == open.session.as_str()).unwrap()["rect"]);
    app.until("lab's terminal in a pane", |s| {
        focused(s).is_some_and(|p| p["terminal"] == open.terminal.as_str() && p["state"] == "running")
    });
    let other = app.peers[studio].key.clone();
    app.peers[lab].yori(&["trust", "add", "--device", &other, "--name", "desk"]);
    app.peers[lab].yori(&["trust", "rm", "laptop", "--yes"]);
    let row = app.until_machine("lab", "not-trusted", Duration::from_secs(20));
    assert_eq!(row["meta"], "doesn't trust this machine");
    app.keep_shot("not-trusted");
    app.click_button("Remove lab…");
    let s = app.until("asked first", |s| s["prompt"]["confirm"] == "Remove");
    let text = s["prompt"]["text"].as_str().unwrap();
    assert!(text.starts_with("Remove lab?") && text.contains("its open pane here closes"), "{}", s["prompt"]);
    app.keep_shot("remove-asked");
    app.click_button("Remove");
    app.until("lab gone from the sidebar, its pane closed", |s| {
        Smoke::machine_row(s, "lab").is_none()
            && !s["panes"].as_array().unwrap().iter().any(|p| p["terminal"] == open.terminal.as_str())
    });
    // (Lab refused this home, so no connection to it was left to close:
    // the close is proved by studio's removal above.)
    let left = app.yori(&["machines", "--json", "--no-check"]);
    assert!(!left.contains("\"lab\""), "{left}");
}

/// The sidebar toggle keybinding (`sidebar.toggle`).
const SIDEBAR_TOGGLE_KEY: &str = if cfg!(target_os = "macos") { "cmd-shift-b" } else { "cmd-alt-b" };

/// Rail: ⌘⇧B (Ctrl+Shift+Alt+B on Linux) collapses the sidebar to the 44 px rail and
/// opens it again; the rail shows each machine (its state dot over its
/// first two letters, its tooltip the row's text), settings and "+ Add
/// machine" (Jump anywhere only in the strip, since 2026-11-12); clicking a machine there opens the full
/// sidebar at its row; dragging the sidebar's edge below 160 px snaps it
/// to the rail, and out of it again. Kept across launches.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn rail() {
    let mut app = Smoke::unlaunched("rail");
    app.add_peer("studio");
    app.add_peer("build");
    app.launch();
    app.until_ready();
    app.until_machine("studio", "direct", WAIT);
    app.until_machine("build", "direct", WAIT);
    app.key(SIDEBAR_TOGGLE_KEY);
    // The panes move over to the rail: its chips one gap from the
    // window's edge, the panes one gap from them (10 px).
    let s = app.until("the rail", |s| {
        s["sidebar"]["rail"] == true
            && s["sidebar"]["machines"].as_array().is_some_and(|m| m.iter().all(|m| m["rail_rect"].is_object()))
    });
    let chip = rect(&Smoke::machine_row(&s, "studio").unwrap()["rail_rect"]);
    assert_eq!(chip.0, 10.0, "the rail's chips one gap from the window's edge: {chip:?}");
    let s = app.until("the panes one gap from the rail's chips", |s| {
        shown(s).first().is_some_and(|p| rect(&p["rect"]).0 == chip.0 + chip.2 + 10.0)
    });
    // The rail's edge, to drag out of it below: in that gap.
    let rail_edge = chip.0 + chip.2 + 5.0;
    let labels = yori_automation::state::labels(&s);
    for want in ["Settings", "Add a machine", "studio · ", "build · "] {
        assert!(labels.iter().any(|l| l.starts_with(want)), "no {want:?} in the rail: {labels:?}");
    }
    // Jump anywhere is the strip's, not the rail's (the owner, 2026-11-12).
    let jumps: Vec<&Value> = s["buttons"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["label"].as_str().is_some_and(|l| l.starts_with("Jump anywhere")))
        .collect();
    assert!(jumps.len() == 1 && rect(&jumps[0]["rect"]).0 > 44.0, "only the strip's box: {jumps:?}");
    app.keep_shot("rail");
    // A machine's hover there: its name, then its row's.
    let studio = Smoke::machine_row(&s, "studio").unwrap();
    app.hover_rect(&studio["rail_rect"]);
    let tip = app.machine_label(&studio["rail_rect"]);
    assert!(tip.starts_with("studio · ") && tip.contains(" ms"), "{tip}");
    app.keep_task_shot("smoke", "hover-rail");
    // A machine in the rail: the full sidebar, at its row.
    let build = Smoke::machine_row(&s, "build").unwrap();
    app.click_rect(&build["rail_rect"]);
    let s = app.until("the full sidebar again", |s| s["sidebar"]["rail"] == false);
    assert!(Smoke::machine_row(&s, "build").unwrap()["rect"].is_object(), "build's row is drawn");
    // Dragging the edge below 160 px snaps it to the rail; out again, back.
    let edge = s["window"]["sidebar"]["width"].as_f64().unwrap();
    let y = 300.0;
    app.input(json!([
        {"type": "pointer", "action": "down", "x": edge, "y": y},
        {"type": "pointer", "action": "move", "x": 120.0, "y": y},
        {"type": "pointer", "action": "up", "x": 120.0, "y": y},
    ]));
    app.until("snapped to the rail", |s| s["sidebar"]["rail"] == true);
    app.input(json!([
        {"type": "pointer", "action": "down", "x": rail_edge, "y": y},
        {"type": "pointer", "action": "move", "x": 240.0, "y": y},
        {"type": "pointer", "action": "up", "x": 240.0, "y": y},
    ]));
    app.until("the full sidebar, 240 px", |s| {
        s["sidebar"]["rail"] == false && s["window"]["sidebar"]["width"].as_f64() == Some(240.0)
    });
    // Kept across launches.
    app.key(SIDEBAR_TOGGLE_KEY);
    app.until("the rail", |s| s["sidebar"]["rail"] == true);
    // Quitting writes the layout as it is: no wait for a write before it.
    app.quit();
    app.launch();
    app.until("the rail after relaunching", |s| s["sidebar"]["rail"] == true);
}
/// Opens: starts its daemon; shows this machine, its sessions (one started
/// by another client) and a terminal that types.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn opens() {
    let mut app = Smoke::new("opens");
    app.until_ready();
    // The window draws: its first frame was presented.
    let s = app.until("a frame drawn", |s| s["perf"]["frames"].as_u64().is_some_and(|n| n > 0));
    assert!(app.daemon().is_some(), "the app started no daemon");
    assert_eq!(s["sidebar"]["machine"]["state"], "local");
    assert!(s["sidebar"]["machine"]["name"].as_str().is_some_and(|n| !n.is_empty()), "{}", s["sidebar"]);
    assert_eq!(s["tabs"].as_array().unwrap().len(), 1);
    assert_eq!(s["sidebar"]["sessions"].as_array().unwrap().len(), 1, "{}", s["sidebar"]);
    assert!(s["window"]["sidebar"]["width"].as_f64() == Some(260.0), "{}", s["window"]);

    // The app was started with YORI_BIN, which it never passes on: its
    // daemon's terminals don't have it.
    app.type_text("echo \"[${YORI_BIN-none}][${YORI_APP_YORI-none}]\"\n");
    app.until("no YORI_BIN in the terminal", |s| focused(s).is_some_and(|p| shows_line(p, "[none][none]")));

    // Typing reaches the shell and its output is drawn.
    app.type_text("echo $((6*7))\n");
    app.until("the shell's answer", |s| focused(s).is_some_and(|p| shows_line(p, "42")));

    // A terminal started elsewhere shows once the window gains focus.
    let other = app.start_elsewhere(Size::new(80, 24));
    app.input(json!([{"type": "focus", "focused": true}]));
    let s = app.until("the other terminal in the sidebar", |s| {
        s["sidebar"]["sessions"].as_array().is_some_and(|a| a.iter().any(|x| x["terminals"][0]["id"] == other.as_str()))
    });
    // Clicking its row opens it in a new tab.
    let row = s["sidebar"]["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["terminals"][0]["id"] == other.as_str())
        .unwrap();
    let (x, y, w, h) = rect(&row["rect"]);
    app.input(json!([{"type": "pointer", "action": "click", "x": x + w / 2.0, "y": y + h / 2.0}]));
    let s = app.until("the other terminal in a tab of its own", |s| {
        s["tabs"].as_array().is_some_and(|t| t.len() == 2)
            && focused(s).is_some_and(|p| p["terminal"] == other.as_str() && p["state"] == "running")
    });
    assert_eq!(s["tabs"][1]["shown"], true, "{}", s["tabs"]);
    // And clicking it again goes to that tab rather than opening another.
    app.run("tab.select-1");
    app.input(json!([{"type": "pointer", "action": "click", "x": x + w / 2.0, "y": y + h / 2.0}]));
    let s = app.until("the same tab shown again", |s| s["tabs"][1]["shown"] == true);
    assert_eq!(s["tabs"].as_array().unwrap().len(), 2);
}

/// Splits: ⌘D and ⌘⇧D, ⌘[ ⌘] in reading order wrapping, a divider
/// dragged and evened, and ⌘W closing a pane, asking first while someone
/// else is on its terminal.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn splits() {
    let mut app = Smoke::new("splits");
    let first = app.until_ready()["focus"].as_str().unwrap().to_string();
    app.key("cmd-d");
    let s = app.until("a second pane, to the right, running", |s| {
        shown(s).len() == 2 && focused(s).is_some_and(|p| p["id"] != first.as_str() && p["state"] == "running")
    });
    let second = s["focus"].as_str().unwrap().to_string();
    let (a, b) = (rect(&pane(&s, &first).unwrap()["rect"]), rect(&pane(&s, &second).unwrap()["rect"]));
    assert!(b.0 > a.0 + a.2 && (b.1 - a.1).abs() < 0.5, "not side by side: {a:?} {b:?}");
    // The gap between them is the theme's (10 px in the Float look).
    assert_eq!(b.0 - (a.0 + a.2), 10.0);
    app.run("pane.split-down");
    let s = app.until("a third pane, below the second", |s| {
        shown(s).len() == 3 && focused(s).is_some_and(|p| p["id"] != second.as_str() && p["state"] == "running")
    });
    let third = s["focus"].as_str().unwrap().to_string();
    let c = rect(&pane(&s, &third).unwrap()["rect"]);
    assert!(c.1 > b.1 && (c.0 - b.0).abs() < 0.5, "not below: {b:?} {c:?}");

    // Reading order: left to right, then top to bottom, wrapping.
    let mut order = Vec::new();
    for _ in 0..4 {
        app.key("cmd-]");
        order.push(app.state()["focus"].as_str().unwrap().to_string());
    }
    assert_eq!(order, vec![first.clone(), second.clone(), third.clone(), first.clone()]);
    app.key("cmd-[");
    assert_eq!(app.state()["focus"], third.as_str());

    // Each pane types to its own terminal.
    app.type_text("echo $((6*7))\n");
    app.until("the answer in the third pane", |s| pane(s, &third).is_some_and(|p| shows_line(p, "42")));
    assert!(!shows_line(pane(&app.state(), &first).unwrap(), "42"));

    // Dragging the divider (the gap is the handle, held at its middle),
    // then evening it.
    let s = app.state();
    let a = rect(&pane(&s, &first).unwrap()["rect"]);
    let (gap_x, mid_y) = (a.0 + a.2 + 5.0, a.1 + a.3 / 2.0);
    app.input(json!([
        {"type": "pointer", "action": "down", "x": gap_x, "y": mid_y},
        {"type": "pointer", "action": "move", "x": gap_x + 120.0, "y": mid_y},
        {"type": "pointer", "action": "up", "x": gap_x + 120.0, "y": mid_y},
    ]));
    let s = app.state();
    let wider = rect(&pane(&s, &first).unwrap()["rect"]);
    assert!((wider.2 - (a.2 + 120.0)).abs() <= 1.0, "dragged 120 px: {a:?} → {wider:?}");
    app.input(json!([{"type": "pointer", "action": "double-click", "x": wider.0 + wider.2 + 5.0, "y": mid_y}]));
    let s = app.state();
    let (a, b) = (rect(&pane(&s, &first).unwrap()["rect"]), rect(&pane(&s, &second).unwrap()["rect"]));
    assert!((a.2 - b.2).abs() <= 1.0, "evened: {a:?} {b:?}");

    // ⌘W on a pane whose terminal someone else watches asks first, and
    // Cancel changes nothing: the pane stays and its terminal keeps running.
    // Someone else is another person: kai, a viewer of the session by a
    // key code (another client of this home is you, D26).
    let p = pane(&s, &third).unwrap();
    let terminal = p["terminal"].as_str().unwrap().to_string();
    let session = yori_client::SessionId::new(p["session"].as_str().unwrap());
    let (kai, here) = app.add_member_here("kai", &session, yori_client::Role::Viewer);
    let watching = app.peers[kai].watch_on(&here, &TerminalId::new(&terminal), true);
    app.until("the watcher in the pane", |s| pane(s, &third).is_some_and(|p| p["others"] == 1));
    app.key("cmd-w");
    app.until("the question", |s| s["prompt"]["text"] == "kai is watching: end it for everyone?");
    app.key("escape");
    let s = app.until("the question gone", |s| s["prompt"].is_null());
    assert!(pane(&s, &third).is_some() && shown(&s).len() == 3, "nothing closed");
    // The daemon itself says it still runs: another client drives it and
    // its shell answers, and the daemon's own list has it running.
    app.still_runs(&terminal);
    // Nobody else on it any more, it closes with no question.
    drop(watching);
    app.until("the watcher gone", |s| pane(s, &third).is_some_and(|p| p["others"] == 0));
    app.input(json!([{"type": "focus", "focused": true}]));
    app.key("cmd-w");
    let s = app.until("two panes left", |s| shown(s).len() == 2);
    assert!(pane(&s, &third).is_none());
    app.gone(&terminal);
    // ⌘W on the last pane anyone has on a terminal ends it: the daemon's
    // own list no longer has it, nor does the sidebar.
    let closing = focused(&s).expect("a pane focused");
    let closing_terminal = closing["terminal"].as_str().unwrap().to_string();
    let closing = closing["id"].as_str().unwrap().to_string();
    app.key("cmd-w");
    let s = app.until("one pane left", |s| shown(s).len() == 1);
    assert!(pane(&s, &closing).is_none());
    app.gone(&closing_terminal);
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("the ended terminal gone from the sidebar", |s| {
        !s["sidebar"]["sessions"].as_array().is_some_and(|a| {
            a.iter().any(|x| {
                x["terminals"].as_array().is_some_and(|t| t.iter().any(|t| t["id"] == closing_terminal.as_str()))
            })
        })
    });
    // A split too small is refused, saying why, and nothing changes.
    for _ in 0..6 {
        if app.try_run("pane.split-right", &[])["ok"] != true {
            break;
        }
    }
    let r = app.try_run("pane.split-right", &[]);
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["error"].as_str().unwrap().contains("20 columns by 5 rows"), "{r}");
}

/// Tabs: ⌘T, ⌘1–9, next and previous, dragging to reorder, the
/// order this device's own in a solo session.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn tabs() {
    let mut app = Smoke::new("tabs");
    app.until_ready();
    app.key("cmd-t");
    app.run("session.new");
    let s = app.until("three tabs, each running", |s| {
        s["tabs"].as_array().is_some_and(|t| t.len() == 3)
            && s["panes"].as_array().unwrap().iter().all(|p| p["state"] == "running")
    });
    let ids: Vec<String> =
        s["tabs"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(s["active_tab"], ids[2].as_str());
    app.key("cmd-1");
    assert_eq!(app.state()["active_tab"], ids[0].as_str());
    app.run("tab.next");
    assert_eq!(app.state()["active_tab"], ids[1].as_str());
    app.run("tab.previous");
    app.run("tab.previous");
    assert_eq!(app.state()["active_tab"], ids[2].as_str(), "previous wraps");
    let r = app.try_run("tab.select-9", &[]);
    assert_eq!(r["ok"], false);
    assert_eq!(app.state()["active_tab"], ids[2].as_str(), "a tab that isn't there changes nothing");
    // Only the shown tab's panes are shown, each tab its own terminal.
    let s = app.state();
    assert_eq!(shown(&s).len(), 1);
    let terminals: std::collections::HashSet<&str> =
        s["panes"].as_array().unwrap().iter().filter_map(|p| p["terminal"].as_str()).collect();
    assert_eq!(terminals.len(), 3);
    // Every tab is its icon only, the selected one too.
    for t in s["tabs"].as_array().unwrap() {
        assert_eq!(rect(&t["rect"]).2, 32.0, "an icon-only tab: {t}");
    }
    // Drag the first tab past the second: a press lifts nothing; moved 4 px it
    // lifts, showing its title, and follows the pointer, the gap where it would
    // land; it lands there once let go.
    let (a, b) = (rect(&s["tabs"][0]["rect"]), rect(&s["tabs"][1]["rect"]));
    let y = a.1 + a.3 / 2.0;
    // Hovered, a tab shows it drags: the open hand.
    app.input(json!([{"type": "pointer", "action": "move", "x": a.0 + 5.0, "y": y}]));
    let hovered = app.state();
    assert_eq!(hovered["window"]["cursor"], "grab", "{}", hovered["window"]);
    app.input(json!([{"type": "pointer", "action": "down", "x": a.0 + 5.0, "y": y}]));
    assert!(app.state()["drag"].is_null(), "a press alone lifts nothing");
    app.input(json!([{"type": "pointer", "action": "move", "x": b.0 + 4.0, "y": y}]));
    let lifted = app.state();
    let drag = &lifted["drag"];
    assert_eq!(drag["kind"], "tab", "{drag}");
    assert_eq!(lifted["window"]["cursor"], "grabbing", "the closed hand while dragging");
    assert_eq!(drag["id"], ids[0].as_str());
    assert!(rect(&drag["rect"]).2 > 32.0, "lifted, it shows its title: {drag}");
    assert!((rect(&drag["rect"]).0 - (b.0 - 1.0)).abs() <= 1.0, "it follows the pointer: {drag}");
    // Past the second, at its group's end: the third is the other session's.
    assert_eq!(drag["target"], json!({"strip": null}), "{drag}");
    let gap = rect(&lifted["tabs"][0]["rect"]);
    assert!(gap.0 > rect(&lifted["tabs"][1]["rect"]).0, "the second made way: {}", lifted["tabs"]);
    assert_eq!(rect(&lifted["tabs"][1]["rect"]).0, a.0, "into the first's place");
    app.keep_task_shot("M5h", "tab-drag");
    app.input(json!([{"type": "pointer", "action": "up", "x": b.0 + 4.0, "y": y}]));
    let s = app.state();
    let after: Vec<&str> = s["tabs"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect();
    assert_eq!(after, vec![ids[1].as_str(), ids[0].as_str(), ids[2].as_str()]);
    assert_eq!(s["active_tab"], ids[0].as_str(), "the dragged tab is shown");
    // Its session is solo: the move is this device's own, kept in
    // `window-state.json`, and its machine keeps no tabs of it.
    let session = s["tabs"][0]["session"].as_str().unwrap().to_string();
    let order: Vec<String> = (0..2).map(|i| s["tabs"][i]["structure"].as_str().unwrap().to_string()).collect();
    until_kept(&app, &session, |kept| kept.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>() == order);
    machine_keeps_no_tabs_of(&mut app, &session);
    // Hovered, the last tab widens to its title and an x, which closes it
    // as ⌘W closes its pane.
    app.input(json!([{"type": "pointer", "action": "move", "x": 600.0, "y": 300.0}]));
    let c = rect(&app.state()["tabs"][2]["rect"]);
    app.input(json!([{"type": "pointer", "action": "move", "x": c.0 + 16.0, "y": c.1 + c.3 / 2.0}]));
    let s = app.state();
    assert!(rect(&s["tabs"][2]["rect"]).2 > 32.0, "hovered, it shows its title: {}", s["tabs"][2]);
    assert_eq!(rect(&s["tabs"][0]["rect"]).2, 32.0, "the others don't");
    app.keep_task_shot("M5e", "tab-hovered");
    let labels = yori_automation::state::labels(&s);
    let close = labels.iter().find(|l| l.starts_with("Close tab ")).unwrap_or_else(|| panic!("no x: {labels:?}"));
    assert!(close.ends_with('W'), "with ⌘W's key: {close}");
    app.click(close);
    app.until("the hovered tab closed", |s| {
        s["tabs"].as_array().is_some_and(|t| t.len() == 2 && t.iter().all(|t| t["id"] != ids[2].as_str()))
    });
    panes_to_tabs(&app);
    owners_private_move(&mut app);
}

/// The `tabs` check's panes, in a solo session: a split's bar lifts its pane;
/// dropped on another pane it goes beside it, or swaps; on the strip it becomes
/// a tab of its own, the same pane still running; Escape puts it back; a
/// one-pane tab's bar drags its tab; `pane.to-tab` and the bar's button, in the
/// zoom button's place.
fn panes_to_tabs(app: &Smoke) {
    let ids = |s: &Value| -> Vec<String> { shown(s).iter().map(|p| p["id"].as_str().unwrap().to_string()).collect() };
    app.run("pane.split-right");
    let s = app.until("a split, both running", |s| {
        let panes = shown(s);
        panes.len() == 2 && panes.iter().all(|p| p["state"] == "running")
    });
    let (left, right) = (ids(&s)[0].clone(), ids(&s)[1].clone());
    let tabs = s["tabs"].as_array().unwrap().len();
    for p in shown(&s) {
        assert_eq!(p["bar"]["to_tab"], true, "the way out, in zoom's place: {}", p["bar"]);
        assert_eq!(p["bar"]["zoomable"], false);
        assert_eq!(p["bar"]["movable"], true);
    }
    let labels = yori_automation::state::labels(&s);
    assert!(labels.contains(&"Move pane to a new tab"), "{labels:?}");
    let at = |s: &Value, id: &str| rect(&pane(s, id).unwrap()["rect"]);
    // The right pane by its bar's title, onto the left pane's left edge.
    let (r, l) = (at(&s, &right), at(&s, &left));
    let bar = (r.0 + 40.0, r.1 + 12.0);
    let over_left = (l.0 + 20.0, l.1 + l.3 / 2.0);
    // Hovered, a split's bar shows it drags; a button on it doesn't.
    app.input(json!([{"type": "pointer", "action": "move", "x": bar.0, "y": bar.1}]));
    let hovered = app.state();
    assert_eq!(hovered["window"]["cursor"], "grab", "{}", hovered["window"]);
    let split = rect(
        &hovered["buttons"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["label"].as_str().is_some_and(|l| l.starts_with("Split")))
            .unwrap()["rect"],
    );
    app.input(
        json!([{"type": "pointer", "action": "move", "x": split.0 + split.2 / 2.0, "y": split.1 + split.3 / 2.0}]),
    );
    let on_button = app.state();
    assert_eq!(on_button["window"]["cursor"], "pointer", "a button clicks: {}", on_button["window"]);
    app.input(json!([{"type": "pointer", "action": "down", "x": bar.0, "y": bar.1}]));
    assert!(app.state()["drag"].is_null(), "a press on the bar only focuses");
    app.input(json!([{"type": "pointer", "action": "move", "x": over_left.0, "y": over_left.1}]));
    let lifted = app.state();
    assert_eq!(lifted["drag"]["kind"], "pane", "{}", lifted["drag"]);
    assert_eq!(lifted["drag"]["target"], json!({"pane": left, "side": "left"}));
    app.keep_task_shot("M5h", "pane-onto-pane");
    // Escape: it goes back, nothing changed.
    app.key("escape");
    let s = app.state();
    assert!(s["drag"].is_null());
    assert_eq!(ids(&s), [left.clone(), right.clone()], "nothing moved");
    // Again, let go there: it goes left of it.
    app.input(json!([
        {"type": "pointer", "action": "down", "x": bar.0, "y": bar.1},
        {"type": "pointer", "action": "move", "x": over_left.0, "y": over_left.1},
        {"type": "pointer", "action": "up", "x": over_left.0, "y": over_left.1},
    ]));
    let s = app.until("the right pane moved left", |s| ids(s) == [right.clone(), left.clone()]);
    assert_eq!(s["tabs"].as_array().unwrap().len(), tabs, "no tab made");
    // Onto the strip, past the group's last tab: a tab of its own there,
    // the same pane, its terminal still running.
    let terminal = pane(&s, &right).unwrap()["terminal"].clone();
    let r = at(&s, &right);
    let strip = rect(&s["strip"]["rect"]);
    let last = s["tabs"].as_array().unwrap().iter().map(|t| rect(&t["rect"])).fold(0.0_f64, |m, t| m.max(t.0 + t.2));
    let onto_strip = (last + 30.0, strip.1 + strip.3 / 2.0);
    app.input(json!([
        {"type": "pointer", "action": "down", "x": r.0 + 40.0, "y": r.1 + 12.0},
        {"type": "pointer", "action": "move", "x": onto_strip.0, "y": onto_strip.1},
    ]));
    let lifted = app.state();
    assert_eq!(lifted["drag"]["target"], json!({"strip": null}), "at its group's end: {}", lifted["drag"]);
    app.keep_task_shot("M5h", "pane-onto-strip");
    app.input(json!([{"type": "pointer", "action": "up", "x": onto_strip.0, "y": onto_strip.1}]));
    let s = app.until("a tab of its own", |s| s["tabs"].as_array().is_some_and(|t| t.len() == tabs + 1));
    assert_eq!(ids(&s), std::slice::from_ref(&right), "shown, alone in its tab");
    let moved = pane(&s, &right).unwrap();
    assert_eq!(moved["terminal"], terminal, "the same pane on the same terminal");
    assert_eq!(moved["state"], "running", "never detached");
    assert_eq!(moved["bar"]["to_tab"], false, "its tab's only pane");
    // A one-pane tab's bar drags its tab.
    let r = at(&s, &right);
    app.input(json!([
        {"type": "pointer", "action": "down", "x": r.0 + 40.0, "y": r.1 + 12.0},
        {"type": "pointer", "action": "move", "x": r.0 + 60.0, "y": r.1 + 40.0},
    ]));
    let drag = app.state()["drag"].clone();
    assert_eq!(drag["kind"], "tab", "{drag}");
    assert_eq!(drag["id"], moved["tab"]);
    app.key("escape");
    assert!(app.state()["drag"].is_null());
    // `pane.to-tab`, and the bar's button.
    app.run("pane.split-down");
    let s = app.until("split again", |s| shown(s).len() == 2 && shown(s).iter().all(|p| p["state"] == "running"));
    let tabs = s["tabs"].as_array().unwrap().len();
    app.run("pane.to-tab");
    let s = app.until("the focused pane in a tab of its own", |s| s["tabs"].as_array().unwrap().len() == tabs + 1);
    assert_eq!(shown(&s).len(), 1);
    app.run("tab.previous");
    app.run("pane.split-right");
    app.until("split once more", |s| shown(s).len() == 2 && shown(s).iter().all(|p| p["state"] == "running"));
    app.click("Move pane to a new tab");
    app.until("its pane in a tab of its own", |s| s["tabs"].as_array().unwrap().len() == tabs + 2);
    let r = app.try_run("pane.to-tab", &[]);
    assert_eq!(r["ok"], false, "a tab's only pane has nothing to leave: {r}");
}

/// The `tabs` check's private move: once someone
/// else is a member of its session, a split's panes stay in their tabs but
/// for its Owner taking one private. Its bar still lifts it, the zoom button
/// stays, over another pane nothing would take it, and over the strip a
/// group of its own makes way; Escape puts it back; let go there, its
/// terminal goes on in a session of its own named after the old one, the
/// same pane in a tab of its own, shown. A tab's only pane never goes:
/// "Move pane to a private session" is refused there.
fn owners_private_move(app: &mut Smoke) {
    app.run("pane.split-right");
    let s = app.until("a split, both running", |s| {
        let panes = shown(s);
        panes.len() == 2 && panes.iter().all(|p| p["state"] == "running")
    });
    let id = |p: &Value| p["id"].as_str().unwrap().to_string();
    let (left, right) = (id(shown(&s)[0]), id(shown(&s)[1]));
    let session = shown(&s)[1]["session"].as_str().unwrap().to_string();
    let name = shown(&s)[1]["session_name"].as_str().unwrap().to_string();
    let tabs = s["tabs"].as_array().unwrap().len();
    // Kai becomes an editor of it: shared, its panes no longer this
    // device's to move, but its Owner's to take private.
    app.add_member_here("kai", &yori_client::SessionId::new(session.clone()), yori_client::Role::Editor);
    let s = app.until("its Owner's panes may go private", |s| {
        shown(s).len() == 2 && shown(s).iter().all(|p| p["bar"]["private"] == true)
    });
    for p in shown(&s) {
        assert_eq!(p["bar"]["to_tab"], false, "no tab of its own in a shared session: {}", p["bar"]);
        assert_eq!(p["bar"]["zoomable"], true, "zoom stays: {}", p["bar"]);
        assert_eq!(p["bar"]["movable"], format!("{name} is shared: its panes stay in their tabs"));
    }
    let at = |s: &Value, id: &str| rect(&pane(s, id).unwrap()["rect"]);
    let (r, l) = (at(&s, &right), at(&s, &left));
    let bar = (r.0 + 40.0, r.1 + 12.0);
    app.input(json!([{"type": "pointer", "action": "move", "x": bar.0, "y": bar.1}]));
    assert_eq!(app.state()["window"]["cursor"], "grab", "its bar drags");
    // Lifted over the other pane: nothing would take it there.
    app.input(json!([
        {"type": "pointer", "action": "down", "x": bar.0, "y": bar.1},
        {"type": "pointer", "action": "move", "x": l.0 + 20.0, "y": l.1 + l.3 / 2.0},
    ]));
    let lifted = app.state();
    assert_eq!(lifted["drag"]["kind"], "pane", "{}", lifted["drag"]);
    assert!(lifted["drag"]["target"].is_null(), "a shared session's panes stay put: {}", lifted["drag"]);
    // Over the strip's end: a group of its own, after the others.
    let strip = rect(&s["strip"]["rect"]);
    let last = s["tabs"].as_array().unwrap().iter().map(|t| rect(&t["rect"])).fold(0.0_f64, |m, t| m.max(t.0 + t.2));
    let onto_strip = (last + 30.0, strip.1 + strip.3 / 2.0);
    app.input(json!([{"type": "pointer", "action": "move", "x": onto_strip.0, "y": onto_strip.1}]));
    let lifted = app.state();
    assert_eq!(lifted["drag"]["target"], json!({"private": true, "before": null}), "{}", lifted["drag"]);
    app.keep_task_shot("M5h", "pane-to-private");
    // Escape: it goes back, nothing asked.
    app.key("escape");
    let s = app.state();
    assert!(s["drag"].is_null());
    assert_eq!(pane(&s, &right).unwrap()["session"], session.as_str(), "nothing moved");
    // Let go there: the same pane, its terminal in a session of its own.
    let terminal = pane(&s, &right).unwrap()["terminal"].clone();
    app.input(json!([
        {"type": "pointer", "action": "down", "x": bar.0, "y": bar.1},
        {"type": "pointer", "action": "move", "x": onto_strip.0, "y": onto_strip.1},
        {"type": "pointer", "action": "up", "x": onto_strip.0, "y": onto_strip.1},
    ]));
    let s = app.until("its terminal in a private session", |s| {
        pane(s, &right).is_some_and(|p| p["session"] != session.as_str() && p["state"] == "running")
    });
    let moved = pane(&s, &right).unwrap();
    assert_eq!(moved["terminal"], terminal, "the same pane on the same terminal");
    assert_eq!(moved["session_name"], format!("{name}-2"), "named after the old one");
    assert_eq!(moved["shown"], true, "its tab is shown");
    assert_eq!(shown(&s).len(), 1, "alone in its tab");
    assert_eq!(s["tabs"].as_array().unwrap().len(), tabs + 1);
    let last = s["tabs"].as_array().unwrap().last().unwrap();
    assert_eq!(last["id"], moved["tab"], "after the others, where it was let go: {}", s["tabs"]);
    assert_eq!(moved["bar"]["private"], false, "private already");
    assert_eq!(moved["bar"]["movable"], true, "a solo session's pane again");
    assert_eq!(pane(&s, &left).unwrap()["session"], session.as_str(), "the other stays");
    // A tab's only pane never goes private: the
    // one left behind isn't offered it, and the command there is refused.
    let stayed = pane(&s, &left).unwrap();
    assert_eq!(stayed["bar"]["private"], false, "its tab's only pane: {}", stayed["bar"]);
    app.input(json!([{"type": "pointer", "action": "click", "x": l.0 + 60.0, "y": l.1 + 80.0}]));
    let r = app.try_run("pane.to-private", &[left.as_str()]);
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["error"].as_str().unwrap().contains("it's its tab's only pane"), "{r}");
}

/// Windows: `window.new` opens a window
/// with a session of its own, each window its own strip; a tab moves
/// between windows by `tab.to-window` and `tab.to-new-window`; a window
/// left with no tab closes; closing a window closes its tabs, asking first
/// when a terminal would end; Jump anywhere says "other window"; the 9th
/// window is refused; quit straight after closing windows and reopen: both
/// windows left are back, and nothing of the closed ones.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn windows() {
    let mut app = Smoke::new("windows");
    app.until_ready();
    let ask_in = |app: &Smoke, window: &str, mut request: Value| {
        request["window"] = json!(window);
        let r = app.ask(request);
        assert_eq!(r["ok"], true, "{r}");
        r
    };
    let ids = |s: &Value| -> Vec<String> {
        s["windows"].as_array().unwrap().iter().map(|w| w["id"].as_str().unwrap().to_string()).collect()
    };
    let window = |s: &Value, id: &str| s["windows"].as_array().unwrap().iter().find(|w| w["id"] == id).cloned();
    let s = app.state();
    assert_eq!(ids(&s).len(), 1, "one window at first");
    assert_eq!(s["limits"]["windows"], 8);
    let first = ids(&s)[0].clone();
    let first_tab = s["tabs"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(s["tabs"][0]["window"], first.as_str());

    // A new window, with a session of its own, at the first's size.
    app.run("window.new");
    let s = app.until("a second window, its terminal running", |s| {
        ids(s).len() == 2 && s["panes"].as_array().unwrap().iter().all(|p| p["state"] == "running")
    });
    let second = ids(&s).into_iter().find(|w| *w != first).unwrap();
    let (one, two) = (window(&s, &first).unwrap(), window(&s, &second).unwrap());
    assert_eq!(one["tabs"], json!([first_tab]), "the first keeps its tab");
    assert_eq!(two["tabs"].as_array().unwrap().len(), 1, "the second its own: {two}");
    assert_eq!(two["size"], one["size"], "at the first's size");
    let second_tab = two["tabs"][0].as_str().unwrap().to_string();
    // Each window's strip shows its own tabs; typing reaches the second's.
    let s = ask_in(&app, &second, json!({"cmd": "state"}));
    assert_eq!(s["window"]["id"], second.as_str());
    assert_eq!(s["strip"]["groups"].as_array().unwrap().len(), 1);
    assert_eq!(s["strip"]["groups"][0]["tabs"], json!([second_tab]));
    ask_in(&app, &second, json!({"cmd": "input", "events": [{"type": "text", "text": "echo second $((20+1))\n"}]}));
    app.until("the second window's terminal answers", |s| {
        s["panes"].as_array().unwrap().iter().any(|p| p["tab"] == second_tab.as_str() && shows_line(p, "second 21"))
    });
    app.keep_task_shot("M5h", "two-windows");
    // Output in a window not acted in is drawn there all the same (one
    // wholly covered draws once it shows): every request below acts in the
    // first.
    ask_in(
        &app,
        &second,
        json!({"cmd": "input", "events": [{"type": "text", "text": "sleep 1; echo later $((2+3))\n"}]}),
    );
    wait_until(WAIT, "the second window drawing its output", || {
        let s = ask_in(&app, &first, json!({"cmd": "state"}));
        assert_eq!(s["window"]["id"], first.as_str());
        let p = s["panes"].as_array().unwrap().iter().find(|p| p["tab"] == second_tab.as_str()).cloned().unwrap();
        let covered =
            s["windows"].as_array().unwrap().iter().any(|w| w["id"] == second.as_str() && w["occluded"] == true);
        if drew_line(&p, "later 5") || (covered && shows_line(&p, "later 5")) {
            Ok(())
        } else {
            Err(p["drawn"].clone())
        }
    });
    // Each window draws only when what it shows changed: two windows with
    // nothing happening draw nothing (neither keeps waking the other).
    app.until_settled();

    // ⌘T in the second window: its tab, there.
    ask_in(&app, &second, json!({"cmd": "do", "command": "tab.new"}));
    let s = app.until("a second tab in the second window", |s| {
        window(s, &second).is_some_and(|w| w["tabs"].as_array().unwrap().len() == 2)
    });
    let moved = window(&s, &second).unwrap()["selected"].as_str().unwrap().to_string();
    assert_ne!(moved, second_tab);
    // Jump anywhere lists every window's tabs, another window's saying so.
    let s = ask_in(&app, &first, json!({"cmd": "state"}));
    assert_eq!(s["window"]["id"], first.as_str());
    ask_in(&app, &first, json!({"cmd": "do", "command": "jump"}));
    let s = ask_in(&app, &first, json!({"cmd": "state"}));
    let items = s["jump"]["items"].as_array().cloned().unwrap_or_default();
    let elsewhere = items.iter().filter(|i| i["detail"].as_str().is_some_and(|d| d.ends_with("other window"))).count();
    assert_eq!(elsewhere, 2, "the second window's two tabs: {items:?}");
    assert!(
        items.iter().any(|i| i["title"].as_str().is_some_and(|t| t.starts_with("Move tab to window: "))),
        "{items:?}"
    );
    ask_in(&app, &first, json!({"cmd": "input", "events": [{"type": "key", "key": "escape"}]}));

    // That tab to the first window: it moves, shown there, its terminal running.
    ask_in(&app, &second, json!({"cmd": "do", "command": "tab.to-window", "args": [first, moved]}));
    let s = app.until("the tab in the first window", |s| {
        window(s, &first).is_some_and(|w| w["tabs"].as_array().unwrap().len() == 2 && w["selected"] == moved.as_str())
    });
    assert_eq!(window(&s, &second).unwrap()["tabs"], json!([second_tab]));
    // ⌘1 in each window is its own first tab.
    ask_in(&app, &first, json!({"cmd": "do", "command": "tab.select-1"}));
    ask_in(&app, &second, json!({"cmd": "do", "command": "tab.select-1"}));
    let s = app.state();
    assert_eq!(window(&s, &first).unwrap()["selected"], first_tab.as_str());
    assert_eq!(window(&s, &second).unwrap()["selected"], second_tab.as_str());
    // A window's only tab doesn't go to a new window: it would be the same.
    let r = app.ask(json!({"cmd": "do", "command": "tab.to-new-window", "window": second}));
    assert_eq!(r["ok"], false, "{r}");
    // Moved back to the second, then the second's only tab to the first: the
    // second, left with none, closes.
    ask_in(&app, &first, json!({"cmd": "do", "command": "tab.to-window", "args": [second, moved]}));
    app.until("both the second's", |s| window(s, &second).is_some_and(|w| w["tabs"].as_array().unwrap().len() == 2));
    ask_in(&app, &second, json!({"cmd": "do", "command": "tab.to-new-window", "args": [moved]}));
    let s = app.until("a third window", |s| ids(s).len() == 3);
    let third = ids(&s).into_iter().find(|w| *w != first && *w != second).unwrap();
    assert_eq!(window(&s, &third).unwrap()["tabs"], json!([moved]));
    ask_in(&app, &third, json!({"cmd": "do", "command": "tab.to-window", "args": [first, moved]}));
    app.until("the third, emptied, closed", |s| ids(s).len() == 2);

    // Closing the second window closes its tab, asking first: its terminal
    // would end. Its tab's terminal goes; the first window stays.
    ask_in(&app, &second, json!({"cmd": "do", "command": "window.close"}));
    // Asked over the window it was asked in, and only there.
    let s = ask_in(&app, &second, json!({"cmd": "state"}));
    assert!(s["prompt"].is_object(), "asked first: {}", s["prompt"]);
    assert!(ask_in(&app, &first, json!({"cmd": "state"}))["prompt"].is_null(), "not over the other window");
    assert_eq!(s["prompt"]["text"], "Close 1 tab? 1 terminal ends.", "{}", s["prompt"]);
    ask_in(&app, &second, json!({"cmd": "input", "events": [{"type": "key", "key": "enter"}]}));
    let s = app.until("the second window closed", |s| ids(s) == [first.clone()]);
    assert!(s["tabs"].as_array().unwrap().iter().all(|t| t["id"] != second_tab.as_str()));

    // The 9th window is refused.
    for _ in 1..8 {
        app.run("window.new");
    }
    app.until("eight windows", |s| ids(s).len() == 8);
    let r = app.try_run("window.new", &[]);
    assert_eq!(r["ok"], false);
    assert!(r["error"].as_str().is_some_and(|e| e.contains("at most 8 windows")), "{r}");
    app.until("each new window's terminal running", |s| {
        s["panes"].as_array().unwrap().iter().all(|p| p["state"] == "running")
    });
    // Down to two, by their close buttons (the OS's own, as the harness
    // stands in for it): each closes asking first.
    let s = app.state();
    for w in ids(&s).into_iter().filter(|w| *w != first).skip(1) {
        ask_in(&app, &w, json!({"cmd": "input", "events": [{"type": "window", "action": "close"}]}));
        assert!(ask_in(&app, &w, json!({"cmd": "state"}))["prompt"].is_object(), "asked");
        ask_in(&app, &w, json!({"cmd": "input", "events": [{"type": "key", "key": "enter"}]}));
        app.until("that window closed", |s| !ids(s).contains(&w));
    }
    let s = app.until("two windows", |s| ids(s).len() == 2);
    let other = ids(&s).into_iter().find(|w| *w != first).unwrap();
    let other_tabs = window(&s, &other).unwrap()["tabs"].clone();

    // Quit and reopen: both windows back, each with its tabs.
    app.quit();
    app.launch();
    let s = app.until("both windows back, their terminals running", |s| {
        ids(s).len() == 2 && s["panes"].as_array().is_some_and(|p| p.iter().all(|p| p["state"] == "running"))
    });
    let titles = |s: &Value, w: &str| -> Vec<String> {
        let tabs = window(s, w).unwrap()["tabs"].as_array().unwrap().clone();
        tabs.iter()
            .map(|t| {
                let tab = s["tabs"].as_array().unwrap().iter().find(|x| x["id"] == *t).unwrap();
                tab["structure"].as_str().unwrap_or_default().to_string()
            })
            .collect()
    };
    // The windows closed just before quitting took their tabs and terminals
    // with them: none comes back, and the machine lists none.
    let rows = s["sidebar"]["sessions"].as_array().unwrap();
    assert!(rows.iter().all(|r| r["state"] == "running"), "nothing closed is left: {rows:?}");
    let back = ids(&s);
    assert!(back.contains(&first) && back.contains(&other), "the same windows: {back:?}");
    assert_eq!(titles(&s, &first).len(), 2, "the first's two tabs");
    assert_eq!(window(&s, &other).unwrap()["tabs"].as_array().unwrap().len(), other_tabs.as_array().unwrap().len());
}

/// Dragging a tab out: 30 px below the
/// strip it is still a reorder, 60 px below it is out and the strip closes
/// up; let go there it opens a window of its own at the first's size, its
/// terminal still attached and typed into; dragged from there onto the
/// first window's strip (macOS and X11) it moves back, and its window, left
/// with none, closes; Escape puts a tab dragged out back; a window's only
/// tab let go nowhere goes back.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn drag_out() {
    let app = Smoke::new("drag_out");
    app.until_ready();
    app.key("cmd-t");
    let s = app.until("two tabs, each running", |s| {
        s["tabs"].as_array().is_some_and(|t| t.len() == 2)
            && s["panes"].as_array().unwrap().iter().all(|p| p["state"] == "running")
    });
    let ids = |s: &Value| -> Vec<String> {
        s["windows"].as_array().unwrap().iter().map(|w| w["id"].as_str().unwrap().to_string()).collect()
    };
    let window =
        |s: &Value, id: &str| s["windows"].as_array().unwrap().iter().find(|w| w["id"] == id).cloned().unwrap();
    let first = ids(&s)[0].clone();
    let tab = s["tabs"][1]["id"].as_str().unwrap().to_string();
    let terminal =
        s["panes"].as_array().unwrap().iter().find(|p| p["tab"] == tab.as_str()).unwrap()["terminal"].clone();
    let t = rect(&s["tabs"][1]["rect"]);
    let strip = rect(&s["strip"]["rect"]);
    let (x, bottom) = (t.0 + 5.0, strip.1 + strip.3);
    let press = json!({"type": "pointer", "action": "down", "x": x, "y": t.1 + t.3 / 2.0});
    let at = |y: f64| json!({"type": "pointer", "action": "move", "x": x, "y": y});

    // 30 px below the strip: still a reorder, the tab in the strip.
    app.input(json!([press, at(bottom + 30.0)]));
    let drag = app.state()["drag"].clone();
    assert_eq!((drag["kind"].as_str(), drag["out"].as_bool()), (Some("tab"), Some(false)), "{drag}");
    // 60 px below: out, the strip closed up, a new window if let go.
    app.input(json!([at(bottom + 60.0)]));
    let s = app.state();
    assert_eq!(s["drag"]["out"], true, "{}", s["drag"]);
    assert_eq!(s["drag"]["target"], "new_window");
    assert!(rect(&s["drag"]["rect"]).1 > bottom, "it follows the pointer: {}", s["drag"]);
    app.keep_task_shot("M5h", "tab-out");
    // Escape: back where it was, nothing opened.
    app.key("escape");
    let s = app.state();
    assert!(s["drag"].is_null());
    assert_eq!(ids(&s).len(), 1);
    // Out again and let go: a window of its own, at the first's size,
    // holding the tab alone, shown, its terminal attached.
    app.input(json!([press, at(bottom + 60.0), {"type": "pointer", "action": "up", "x": x, "y": bottom + 60.0}]));
    let s = app.until("a second window holding the tab", |s| ids(s).len() == 2);
    let second = ids(&s).into_iter().find(|w| *w != first).unwrap();
    let (one, two) = (window(&s, &first), window(&s, &second));
    assert_eq!(two["tabs"], json!([tab]));
    assert_eq!(two["selected"], tab.as_str());
    assert_eq!(two["size"], one["size"], "at the first's size");
    assert_eq!(one["tabs"].as_array().unwrap().len(), 1, "the first keeps its other tab");
    let moved = s["panes"].as_array().unwrap().iter().find(|p| p["tab"] == tab.as_str()).unwrap();
    assert_eq!(moved["terminal"], terminal, "the same terminal");
    let ask_in = |w: &str, mut request: Value| {
        request["window"] = json!(w);
        let r = app.ask(request);
        assert_eq!(r["ok"], true, "{r}");
        r
    };
    ask_in(&second, json!({"cmd": "input", "events": [{"type": "text", "text": "echo out $((40+3))\n"}]}));
    let s = app.until("its terminal answers in the new window", |s| {
        s["panes"].as_array().unwrap().iter().any(|p| p["tab"] == tab.as_str() && shows_line(p, "out 43"))
    });
    // One session, a terminal in each window: each window's sidebar lists
    // only the terminal shown in it (by terminal).
    let stays = s["panes"].as_array().unwrap().iter().find(|p| p["tab"] != tab.as_str()).unwrap()["terminal"].clone();
    let drawn = |s: &Value, t: &Value| {
        s["sidebar"]["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|r| r["terminals"].as_array().cloned().unwrap_or_default())
            .any(|x| x["id"] == *t && x["rect"].is_object())
    };
    let (in_first, in_second) = (ask_in(&first, json!({"cmd": "state"})), ask_in(&second, json!({"cmd": "state"})));
    assert!(
        drawn(&in_first, &stays) && !drawn(&in_first, &terminal),
        "the first lists only its own: {}",
        in_first["sidebar"]["sessions"]
    );
    assert!(
        drawn(&in_second, &terminal) && !drawn(&in_second, &stays),
        "the second only its own: {}",
        in_second["sidebar"]["sessions"]
    );

    // Onto the first window's strip, where the platform says where windows
    // are (macOS, X11): it moves back, and its window, left with none, closes.
    let (a, b) = (two["screen"].clone(), one["screen"].clone());
    if cfg!(target_os = "macos") || std::env::var_os("YORI_SMOKE_WAYLAND").is_none() {
        assert!(a.is_object() && b.is_object(), "macOS and X11 say where windows are: {a} {b}");
    }
    if a.is_object() && b.is_object() {
        let (a, b) = (rect(&a), rect(&b));
        let s2 = ask_in(&second, json!({"cmd": "state"}));
        let t = rect(&s2["tabs"].as_array().unwrap().iter().find(|t| t["id"] == tab.as_str()).unwrap()["rect"]);
        let strip1 = rect(&app.ask(json!({"cmd": "state", "window": first}))["strip"]["rect"]);
        // The first window's strip's end, on the screen, in the second's terms.
        let (gx, gy) = (b.0 + strip1.0 + strip1.2 - 20.0, b.1 + strip1.1 + strip1.3 / 2.0);
        let (lx, ly) = (gx - a.0, gy - a.1);
        assert!(
            !(0.0..a.2).contains(&lx) || !(0.0..a.3).contains(&ly),
            "outside the second window: {lx},{ly} of {a:?}"
        );
        ask_in(
            &second,
            json!({"cmd": "input", "events": [
                {"type": "pointer", "action": "down", "x": t.0 + 5.0, "y": t.1 + t.3 / 2.0},
                {"type": "pointer", "action": "move", "x": lx, "y": ly},
            ]}),
        );
        let s = ask_in(&second, json!({"cmd": "state"}));
        assert_eq!(s["drag"]["target"]["window"], first.as_str(), "over the first: {}", s["drag"]);
        ask_in(&second, json!({"cmd": "input", "events": [{"type": "pointer", "action": "up", "x": lx, "y": ly}]}));
        let s = app.until("back in the first window, the second closed", |s| ids(s) == [first.clone()]);
        assert!(window(&s, &first)["tabs"].as_array().unwrap().contains(&json!(tab)));
    } else {
        // Wayland: moving into another window is `tab.to-window`.
        ask_in(&second, json!({"cmd": "do", "command": "tab.to-window", "args": [first, tab]}));
        app.until("back in the first window, the second closed", |s| ids(s) == [first.clone()]);
    }

    // A window's only tab let go nowhere goes back: a new window would be
    // this one. The other tab closed first.
    let s = app.state();
    let other = s["tabs"].as_array().unwrap().iter().find(|t| t["id"] != tab.as_str()).unwrap()["id"].clone();
    let order = window(&s, &first)["tabs"].as_array().unwrap().clone();
    let n = order.iter().position(|t| *t == other).unwrap() + 1;
    app.run(&format!("tab.select-{n}"));
    app.run("pane.close");
    let s = app.until("one tab left", |s| s["tabs"].as_array().is_some_and(|t| t.len() == 1));
    let t = rect(&s["tabs"][0]["rect"]);
    let (x, y) = (t.0 + 5.0, t.1 + t.3 / 2.0);
    app.input(json!([
        {"type": "pointer", "action": "down", "x": x, "y": y},
        {"type": "pointer", "action": "move", "x": x, "y": bottom + 80.0},
    ]));
    assert!(app.state()["drag"]["target"].is_null(), "nowhere to go");
    app.input(json!([{"type": "pointer", "action": "up", "x": x, "y": bottom + 80.0}]));
    let s = app.state();
    assert_eq!(ids(&s).len(), 1, "no window opened");
    assert_eq!(s["tabs"].as_array().unwrap().len(), 1, "the tab back where it was");
}

/// Strip: 40 tabs in two
/// sessions' groups, each behind its label, overflow the strip: tabs,
/// each its icon only, stay 32 px, labels shorten to 6
/// characters, the strip scrolls sideways
/// (the wheel over it) and the selected tab always stays in view; ⌘1–9,
/// the next and previous keys and the next session's key cross groups;
/// a tab dragged moves only within its group, and this device keeps it so
/// (a solo session's tabs are its own); a group dragged by
/// its label moves, this device's own order. With `YORI_SMOKE_SHOTS=<folder>` it keeps the pictures of
/// the screens with no board (overflow, dragging).
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn strip() {
    let mut app = Smoke::with_settings("strip", Some("cursor_blink = false\n"), (960.0, 640.0), &[]);
    let launched = app.until_ready()["active_tab"].clone();
    let shot = |app: &Smoke, name: &str| {
        if let Some(dir) = std::env::var_os("YORI_SMOKE_SHOTS").map(PathBuf::from) {
            std::fs::create_dir_all(&dir).unwrap();
            let r = app.ask(json!({"cmd": "shot", "path": dir.join(name)}));
            assert_eq!(r["ok"], true, "{r}");
        }
    };
    // Two sessions started elsewhere, in folders that name them; each
    // opened here (its first tab), then 19 more tabs each, every tab's
    // program setting its title.
    let mut sessions = Vec::new();
    for name in ["api-server", "docs-site"] {
        std::fs::create_dir_all(app.root.join("h").join(name)).unwrap();
        let folder = Some(app.root.join("h").join(name));
        let what = StartTerminal {
            session: None,
            folder,
            command: None,
            size: Size::new(80, 24),
            keep: Some(false),
            conversation: None,
        };
        let client = app.client();
        let started = app.runtime.block_on(async { tokio::time::timeout(WAIT, client.start(what)).await });
        sessions.push(started.expect("started in time").expect("started").session.as_str().to_string());
    }
    let titles = ["server", "tests", "logs", "build", "watch"];
    let titled = |app: &Smoke, n: usize| {
        app.until("the new tab at a prompt", |s| focused(s).is_some_and(|p| p["state"] == "running" && shows(p, "$")));
        app.type_text(&format!("printf '\\033]2;{} {n}\\007'; clear\n", titles[n % titles.len()]));
    };
    for session in &sessions {
        let r = app.try_run("session.open", &[session]);
        assert_eq!(r["ok"], true, "{r}");
        titled(&app, 0);
        for n in 1..3 {
            app.run("tab.new");
            titled(&app, n);
        }
    }
    // The first launch's tab closed: two groups of three, as the board draws them.
    let s = app.state();
    let at = s["tabs"].as_array().unwrap().iter().position(|t| t["id"] == launched).unwrap();
    app.run(&format!("tab.select-{}", at + 1));
    app.run("pane.close");
    app.until("two groups of three", |s| s["tabs"].as_array().is_some_and(|t| t.len() == 6));
    app.run("tab.select-2");
    app.input(json!([{"type": "pointer", "action": "move", "x": 600.0, "y": 300.0}]));
    shot(&app, "strip-groups.png");
    // Then 17 more in each: 40 in all.
    for session in &sessions {
        let r = app.try_run("session.open", &[session]);
        assert_eq!(r["ok"], true, "{r}");
        for n in 3..20 {
            app.run("tab.new");
            titled(&app, n);
        }
    }
    let first_session = sessions[0].clone();
    let tabs = |s: &Value| s["tabs"].as_array().cloned().unwrap_or_default();
    let s = app.until("40 tabs in two groups, every pane running and titled", |s| {
        tabs(s).len() == 40
            && s["strip"]["groups"].as_array().is_some_and(|g| g.len() == 2)
            && s["panes"].as_array().unwrap().iter().all(|p| p["state"] == "running")
            && tabs(s).iter().all(|t| t["title"].as_str().is_some_and(|t| t.contains(' ')))
    });
    let groups = s["strip"]["groups"].as_array().unwrap();
    assert_eq!(groups[0]["session"], first_session.as_str());
    assert_eq!(groups[0]["tabs"].as_array().unwrap().len(), 20);
    for t in tabs(&s) {
        assert!(t["group"]["label"].is_string(), "every tab has its group: {t}");
        // Its icon only, nothing hovered (the model's tests
        // shrink a hovered one's title).
        assert!(t["rect"].is_null() || rect(&t["rect"]).2 == 32.0, "{t}");
    }
    // Full: labels shortened, tabs out of view, the selected one in it.
    let drawn = groups[1]["drawn"].as_str().unwrap();
    assert!(drawn.chars().count() <= 6, "the label shortened: {drawn:?}");
    let in_view = |s: &Value, id: &Value| tabs(s).iter().any(|t| t["id"] == *id && t["in_view"] == true);
    let active = s["active_tab"].clone();
    assert!(in_view(&s, &active), "the selected tab in view: {}", s["strip"]);
    assert!(tabs(&s).iter().any(|t| t["in_view"] == false), "some out of view");
    // The wheel over the strip scrolls it, never the selected tab out of view.
    let strip = rect(&s["strip"]["rect"]);
    let (sx, sy) = (strip.0 + strip.2 / 2.0, strip.1 + strip.3 / 2.0);
    app.input(json!([{"type": "scroll", "x": sx, "y": sy, "rows": -50}]));
    let s = app.state();
    assert!(in_view(&s, &active), "{}", s["strip"]);
    // ⌘1 shows the first; the strip scrolls back to it.
    app.key("cmd-1");
    let s = app.until("the first tab shown and in view", |s| {
        s["active_tab"] == s["tabs"][0]["id"] && s["tabs"][0]["in_view"] == true
    });
    app.input(json!([{"type": "scroll", "x": sx, "y": sy, "rows": 3}]));
    let s2 = app.until("scrolled a little", |s| s["strip"]["scroll"].as_f64().unwrap_or(0.0) > 0.0);
    assert!(in_view(&s2, &s["tabs"][0]["id"]), "{}", s2["strip"]);
    // The picture: the second group's third tab shown, more beyond either end.
    app.run("tab.select-1");
    app.run("tab.next-session");
    app.run("tab.next");
    app.run("tab.next");
    app.input(json!([{"type": "pointer", "action": "move", "x": 600.0, "y": 300.0}]));
    shot(&app, "strip-overflow.png");
    // Next and previous cross groups and wrap; the next session's key goes
    // to the next group's first tab.
    app.run("tab.select-1");
    app.run("tab.previous");
    let s = app.state();
    assert_eq!(s["active_tab"], s["tabs"][39]["id"], "previous wraps to the last");
    app.run("tab.next");
    app.run("tab.next-session");
    let s = app.state();
    assert_eq!(s["active_tab"], s["tabs"][20]["id"], "the second group's first tab");
    app.run("tab.previous");
    let s = app.state();
    assert_eq!(s["active_tab"], s["tabs"][19]["id"], "back across the groups");
    // Drag the second group's first tab over its second: it moves, and
    // this device keeps it so (a solo session's tabs are its own).
    let (moved, past) = (s["tabs"][20]["id"].clone(), s["tabs"][21]["id"].clone());
    // The 22nd shown, so the 21st is in view left of it. The strip is drawn
    // after each step (the state draws it), so it scrolls the same way
    // every time: from the first tab, to the 22nd at its right end. Lifted,
    // the 21st widens and pushes the 22nd past that end; moved after it,
    // the strip stays where it is while the drag lasts (the `strip_drag`
    // check) and scrolls to keep it in
    // view only once it's dropped, by a release with no motion of its own.
    app.run("tab.select-1");
    app.until("the first tab shown", |s| s["active_tab"] == s["tabs"][0]["id"]);
    app.run("tab.next-session");
    app.until("the 21st tab shown", |s| s["active_tab"] == moved);
    app.run("tab.next");
    let s = app.until("the 22nd tab shown", |s| s["active_tab"] == past);
    assert_eq!(s["tabs"][20]["in_view"], true, "{}", s["strip"]);
    // Moved onto the next, it lands past it.
    let (a, b) = (rect(&s["tabs"][20]["rect"]), rect(&s["tabs"][21]["rect"]));
    app.input(json!([{"type": "pointer", "action": "down", "x": a.0 + 5.0, "y": a.1 + a.3 / 2.0}]));
    app.input(json!([{"type": "pointer", "action": "move", "x": b.0 + 4.0, "y": b.1 + b.3 / 2.0}]));
    shot(&app, "strip-drag.png");
    app.input(json!([{"type": "pointer", "action": "up", "x": b.0 + 4.0, "y": b.1 + b.3 / 2.0}]));
    let s =
        app.until("the dragged tab after the next", |s| s["tabs"][21]["id"] == moved && s["tabs"][20]["id"] == past);
    let second = s["strip"]["groups"][1]["session"].as_str().unwrap().to_string();
    let moved_key = s["tabs"][21]["structure"].as_str().unwrap().to_string();
    until_kept(&app, &second, |kept| kept.get(1).is_some_and(|(id, _)| *id == moved_key));
    machine_keeps_no_tabs_of(&mut app, &second);
    // Dragging into another group moves nothing.
    let (c, d) = (rect(&s["tabs"][21]["rect"]), rect(&s["tabs"][19]["rect"]));
    app.input(json!([
        {"type": "pointer", "action": "down", "x": c.0 + 5.0, "y": c.1 + c.3 / 2.0},
        {"type": "pointer", "action": "move", "x": d.0 + d.2 / 2.0, "y": d.1 + d.3 / 2.0},
        {"type": "pointer", "action": "up", "x": d.0 + d.2 / 2.0, "y": d.1 + d.3 / 2.0},
    ]));
    let after = app.state();
    assert_eq!(after["tabs"][21]["id"], moved, "a tab stays in its session's group");
    assert_eq!(after["message"], "a tab stays in its session's group", "saying why");
    // A group by its label: dragged onto the first, it goes first.
    app.run("tab.select-1");
    app.run("tab.next-session");
    let s = app.until("the second label drawn in view", |s| s["strip"]["groups"][1]["rect"].is_object());
    let l = rect(&s["strip"]["groups"][1]["rect"]);
    // Onto the middle of a first group's tab wholly in view: where the
    // strip's left edge falls (a tab or the gap between two) depends on how
    // it last scrolled.
    let first_group = s["strip"]["groups"][0]["tabs"].clone();
    let onto = s["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["in_view"] == true && first_group.as_array().unwrap().contains(&t["id"]))
        .map(|t| rect(&t["rect"]))
        .unwrap_or_else(|| panic!("no tab of the first group in view: {}", s["strip"]));
    let (ox, oy) = (onto.0 + onto.2 / 2.0, onto.1 + onto.3 / 2.0);
    app.input(json!([
        {"type": "pointer", "action": "down", "x": l.0 + l.2 / 2.0, "y": l.1 + l.3 / 2.0},
        {"type": "pointer", "action": "move", "x": ox, "y": oy},
        {"type": "pointer", "action": "up", "x": ox, "y": oy},
    ]));
    let s = app.until("the second group first", |s| s["strip"]["groups"][0]["session"] == second.as_str());
    assert_eq!(s["strip"]["groups"][1]["session"], first_session.as_str());
}

/// Exited: the pane stays, with its code and last lines, and the
/// terminal stays listed, exited; ⌘W closes the pane and removes it.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn exited() {
    let app = Smoke::new("exited");
    app.until_ready();
    app.run("pane.split-right");
    let s = app.until("a second pane at a prompt", |s| {
        shown(s).len() == 2 && focused(s).is_some_and(|p| p["state"] == "running" && shows(p, "$"))
    });
    let id = s["focus"].as_str().unwrap().to_string();
    app.type_text("echo last words; exit 3\n");
    let s = app.until("the pane to say its program exited", |s| pane(s, &id).is_some_and(|p| p["state"] == "exited"));
    let p = pane(&s, &id).unwrap();
    assert_eq!(p["exit_code"], 3, "{p}");
    assert_eq!(p["note"], "exited with code 3");
    assert!(shows_line(p, "last words"), "{}", summary(&s));
    assert_eq!(shown(&s).len(), 2, "panes don't vanish");
    // Ending it again is refused: its program has already ended.
    let r = app.try_run("terminal.end", &[]);
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["error"].as_str().unwrap().contains("already ended"), "{r}");
    // It stays listed, exited, until its pane is closed, which removes it.
    let terminal = p["terminal"].as_str().unwrap().to_string();
    let listed = |s: &Value| {
        s["sidebar"]["sessions"].as_array().is_some_and(|a| {
            a.iter().any(|x| x["terminals"].as_array().is_some_and(|t| t.iter().any(|t| t["id"] == terminal.as_str())))
        })
    };
    let s = app.until("it listed exited in the sidebar", |s| listed(s));
    let row = s["sidebar"]["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|x| x["terminals"].as_array().unwrap())
        .find(|t| t["id"] == terminal.as_str())
        .unwrap()
        .clone();
    assert_eq!((row["state"].as_str(), row["exit_code"].as_u64()), (Some("exited"), Some(3)), "{row}");
    app.run("pane.close");
    app.until("one pane left, and it removed from the list", |s| shown(s).len() == 1 && !listed(s));
}

/// Watch: another person (Kai, an editor of the session by a key code:
/// D26) asks, ⌘Y hands over, and he drives at a bigger size; the pane is
/// cropped and says who drives, while a pane beside it drives a terminal
/// of its own (control is per terminal); ⌘J takes control.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn watch() {
    let mut app = Smoke::new("watch");
    let s = app.until_ready();
    let p = focused(&s).unwrap().clone();
    assert_eq!(p["driving"], true, "the first to attach drives");
    let terminal = TerminalId::new(p["terminal"].as_str().unwrap());
    let session = yori_client::SessionId::new(p["session"].as_str().unwrap());
    let cells = (p["cells"]["cols"].as_u64().unwrap() as u16, p["cells"]["rows"].as_u64().unwrap() as u16);
    // Kai watches with a bigger window and asks; ⌘Y hands over.
    let big = Size::new(cells.0 + 40, cells.1 + 10);
    let (kai, here) = app.add_member_here("kai", &session, yori_client::Role::Editor);
    let mut attachment = app.peers[kai].watch_on_at(&here, &terminal, big, true);
    attachment.take().expect("ask");
    app.until("kai's card", |s| focused(s).is_some_and(|p| p["card"]["asker"] == "kai"));
    app.key("cmd-y");
    m6::hears(
        &app.peers[kai],
        &mut attachment,
        "he drives",
        |e| matches!(e, yori_client::Event::Driver(Some(m)) if m.is_you),
    );
    let s = app.until("the pane to watch, cropped", |s| {
        focused(s).is_some_and(|p| p["driving"] == false && p["driver"] == "kai" && p["cropped"] == true)
    });
    let p = focused(&s).unwrap();
    assert_eq!(p["size"], json!({"cols": big.cols, "rows": big.rows}), "the terminal has its driver's size");
    let watched = p["id"].as_str().unwrap().to_string();
    let shot = app.shot("cropped");
    assert!(shot.is_some(), "a shot of the cropped pane");
    if let Some(path) = shot {
        let _ = std::fs::remove_file(path);
    }
    // Control is per terminal: a pane beside it drives a terminal of its
    // own in the same session while this one still watches.
    app.run("pane.split-right");
    let s = app.until("a second pane driving its own terminal", |s| {
        shown(s).len() == 2
            && focused(s)
                .is_some_and(|f| f["id"] != watched.as_str() && f["state"] == "running" && f["driving"] == true)
    });
    let first = pane(&s, &watched).unwrap();
    assert_eq!((first["driving"].as_bool(), first["driver"].as_str()), (Some(false), Some("kai")), "{first}");
    assert_eq!(focused(&s).unwrap()["session"], first["session"]);
    app.run("pane.close");
    app.until("the watching pane alone again", |s| shown(s).len() == 1 && s["focus"] == watched.as_str());
    // ⌘J takes it back; the terminal follows this pane's size again.
    app.key("cmd-j");
    let s = app.until("the pane to drive at its own size", |s| {
        focused(s).is_some_and(|p| p["driving"] == true && p["size"] == p["cells"] && p["cropped"] == false)
    });
    assert_eq!(focused(&s).unwrap()["driver"], "test");
    drop(attachment);
}

/// Relaunch: from a part 1 `layout.json` (format 1), whose tab becomes
/// its solo session's layout on this device, kept in `window-state.json` in this
/// format and never sent; then quit and
/// reopen: the tabs come back from the file with their terminals still
/// running, and one that ended meanwhile shows its last screen and says it
/// exited. Then with the machine
/// stopped: its tabs are shown, dimmed, each pane saying it waits, and
/// nothing starts a daemon; a split still needs the
/// machine, but closing a pane is this device's own, drawn and kept at
/// once, and the next launch (the machine still stopped) has it so. With
/// `YORI_SMOKE_SHOTS=<folder>` it keeps that picture (no board yet).
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn relaunch() {
    let mut app = Smoke::unlaunched("relaunch");
    // Part 1's layout of two terminals of one session, side by side.
    let one = app.start_elsewhere(Size::new(80, 24));
    let client = app.client();
    let session = app.runtime.block_on(async {
        let list = client.sessions().await.expect("the list");
        list.now().into_iter().find(|s| s.terminals.iter().any(|t| t.id == one)).expect("its session").id
    });
    let what = StartTerminal {
        session: Some(session.clone()),
        folder: None,
        command: None,
        size: Size::new(80, 24),
        keep: Some(false),
        conversation: None,
    };
    let two =
        app.runtime.block_on(async { tokio::time::timeout(WAIT, client.start(what)).await }).unwrap().unwrap().terminal;
    let path = app.app_home.join("layout.json");
    let mut layout: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    layout["tabs"] = json!([{"root": {"split": {"axis": "right", "ratio": 0.5,
        "first": {"pane": {"terminal": one.as_str()}}, "second": {"pane": {"terminal": two.as_str()}}}}, "focus": 0}]);
    std::fs::write(&path, layout.to_string()).unwrap();
    app.launch();
    let s = app.until("part 1's tab, both attached", |s| {
        shown(s).len() == 2
            && shown(s).iter().all(|p| p["state"] == "running")
            && s["tabs"].as_array().unwrap().len() == 1
    });
    assert_eq!(focused(&s).unwrap()["terminal"], one.as_str(), "its focus came over");
    // A solo session: its tab is this device's own, never sent.
    let kept = until_kept(&app, session.as_str(), |kept| kept.len() == 1);
    assert_eq!(kept[0].1, [one.as_str().to_string(), two.as_str().to_string()], "both side by side");
    machine_keeps_no_tabs_of(&mut app, session.as_str());
    let saved = wait_until(WAIT, "layout.json written again, the copy of the state", || {
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        if saved["version"] == 3 { Ok(saved) } else { Err(saved) }
    });
    assert!(saved.get("tabs").is_none(), "no part 1 tabs in this format: {saved}");
    assert_eq!(saved["window"], layout["window"], "the window kept");

    app.until_ready();
    app.type_text("echo before $((40+2))\n");
    app.until("the first pane's answer", |s| focused(s).is_some_and(|p| shows_line(p, "before 42")));
    app.run("pane.split-down");
    let s = app
        .until("three panes running", |s| shown(s).len() == 3 && focused(s).is_some_and(|p| p["state"] == "running"));
    let before: Vec<(String, (f64, f64, f64, f64))> =
        shown(&s).iter().map(|p| (p["terminal"].as_str().unwrap().to_string(), rect(&p["rect"]))).collect();
    let focus_terminal = focused(&s).unwrap()["terminal"].as_str().unwrap().to_string();
    let daemon = app.daemon().expect("a daemon runs");
    app.quit();
    // The daemon outlives the app, with every terminal.
    assert_eq!(app.daemon(), Some(daemon), "quitting the app left the daemon running");
    // One terminal ends while the app is closed.
    let ended = TerminalId::new(before[1].0.clone());
    app.runtime
        .block_on(async { tokio::time::timeout(WAIT, client.end(&ended)).await })
        .expect("ended in time")
        .expect("ended");
    app.launch();
    // The one that ended is still listed, exited: its pane shows its
    // last screen and says so.
    let s = app.until("the layout back, the others attached, the ended one exited", |s| {
        let panes = shown(s);
        panes.len() == 3
            && panes.iter().filter(|p| p["state"] == "running").count() == 2
            && panes.iter().any(|p| p["terminal"] == ended.as_str() && p["state"] == "exited")
    });
    let after: Vec<(String, (f64, f64, f64, f64))> =
        shown(&s).iter().map(|p| (p["terminal"].as_str().unwrap().to_string(), rect(&p["rect"]))).collect();
    assert_eq!(after, before, "the same terminals in the same places");
    assert_eq!(focused(&s).unwrap()["terminal"], focus_terminal.as_str());
    let gone = shown(&s).into_iter().find(|p| p["terminal"] == ended.as_str()).unwrap().clone();
    assert!(gone["note"].as_str().is_some_and(|n| n.starts_with("exited")), "{gone}");
    let first = shown(&s)[0]["id"].as_str().unwrap().to_string();
    app.until("the first pane's screen as it was", |s| pane(s, &first).is_some_and(|p| shows_line(p, "before 42")));
    assert_eq!(app.daemon(), Some(daemon), "the app reached the same daemon, not a new one");

    // The machine stopped: this check's own daemon, by the pid its home's
    // lock names, and the app given a `yori` that starts none.
    app.quit();
    drop(client);
    app.client = None;
    // SAFETY: a plain signal to this check's own daemon (`daemon()` read
    // its pid from this home's lock and checked its command line).
    unsafe { libc::kill(daemon as i32, libc::SIGTERM) };
    wait_until(PROCESS_WAIT, "the daemon to stop", || app.daemon().map_or(Ok(()), Err));
    let refuses = app.root.join("no-yori");
    std::fs::write(&refuses, "#!/bin/sh\necho \"$*\" >> \"$0.asked\"\nexit 1\n").unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&refuses, std::fs::Permissions::from_mode(0o700)).unwrap();
    for (k, v) in app.env.iter_mut() {
        if k == "YORI_BIN" {
            *v = refuses.display().to_string();
        }
    }
    app.launch();
    let s = app.until("its tabs from the launch cache, dimmed, every pane waiting", |s| {
        let tabs = s["tabs"].as_array().unwrap();
        tabs.len() == 1
            && tabs.iter().all(|t| t["dimmed"] == true && t["dulled"] == true)
            && shown(s).len() == 3
            && shown(s).iter().all(|p| p["state"] == "waiting")
    });
    let notes: Vec<&str> = shown(&s).iter().map(|p| p["note"].as_str().unwrap_or_default()).collect();
    assert!(
        notes.iter().all(|n| *n == "not connected to the daemon" || *n == "connecting to the daemon…"),
        "{notes:?}"
    );
    let after: Vec<String> = shown(&s).iter().map(|p| p["terminal"].as_str().unwrap().to_string()).collect();
    assert_eq!(after, before.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>(), "the same panes");
    if let Some(dir) = std::env::var_os("YORI_SMOKE_SHOTS").map(PathBuf::from) {
        std::fs::create_dir_all(&dir).unwrap();
        let r = app.ask(json!({"cmd": "shot", "path": dir.join("strip-not-answering.png")}));
        assert_eq!(r["ok"], true, "{r}");
    }
    // A split starts a terminal there, so it waits for the machine...
    let r = app.try_run("pane.split-right", &[]);
    assert_eq!(r["ok"], false, "no machine to start its terminal: {r}");
    // ...but closing a pane is this device's own, at once.
    app.run("pane.close");
    let s = app.until("two panes, the focused one closed", |s| shown(s).len() == 2);
    let left: Vec<String> = shown(&s).iter().map(|p| p["terminal"].as_str().unwrap().to_string()).collect();
    assert!(!left.contains(&focus_terminal), "{left:?}");
    until_kept(&app, session.as_str(), |kept| kept.len() == 1 && kept[0].1 == left);
    app.quit();
    app.launch();
    let s = app.until("the solo session's layout as this device left it, the machine still stopped", |s| {
        shown(s).len() == 2 && shown(s).iter().all(|p| p["state"] == "waiting")
    });
    let again: Vec<String> = shown(&s).iter().map(|p| p["terminal"].as_str().unwrap().to_string()).collect();
    assert_eq!(again, left, "kept by this device alone");
    assert_eq!(app.daemon(), None, "nothing started a daemon");
}

/// The startup notices sent on `display` from now on, as a panel hears them.
#[cfg(not(target_os = "macos"))]
fn startup_notices(display: &str) -> std::sync::mpsc::Receiver<String> {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::Event;
    use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt as _, EventMask};
    let (conn, screen) = x11rb::connect(Some(display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let hears = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    conn.change_window_attributes(root, &hears).unwrap().check().unwrap();
    let (tx, notices) = std::sync::mpsc::channel();
    // It ends with the display.
    std::thread::spawn(move || {
        let mut heard = Vec::new();
        while let Ok(event) = conn.wait_for_event() {
            let Event::ClientMessage(part) = event else { continue };
            heard.extend(part.data.as_data8());
            if let Some(end) = heard.iter().position(|b| *b == 0) {
                let _ = tx.send(String::from_utf8_lossy(&heard[..end]).into_owned());
                heard.clear();
            }
        }
    });
    notices
}

/// Yori opened while it runs: the running app is asked to come forward and
/// the second start ends well; while it hangs, a window says so; while it is
/// closing, the second start waits and opens.
#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn second_start() {
    let ended =
        |mut again: Child| wait_until(PROCESS_WAIT, "the second start to end", || again.try_wait().unwrap().ok_or(()));
    let mut app = Smoke::on_own_x11("second_start");
    app.until_ready();
    // Each time the window acted in last, of two.
    let on_screen = |app: &Smoke| -> Vec<String> {
        app.on_x("xdotool", &["search", "--sync", "--class", "yori"]).lines().map(String::from).collect()
    };
    let (first, first_on_screen) = (app.state()["window"]["id"].clone(), on_screen(&app)[0].clone());
    app.run("window.new");
    let s = app.until("a second window's terminal", |s| {
        s["windows"].as_array().unwrap().len() == 2 && shown(s).iter().any(|p| p["state"] == "running")
    });
    let second = s["window"]["id"].clone();
    assert_ne!(first, second);
    let second_on_screen = on_screen(&app).into_iter().find(|w| *w != first_on_screen).unwrap();
    app.env.push(("DESKTOP_STARTUP_ID".into(), "a launch \"again\"_TIME1".into()));
    let notices = startup_notices(&app.own_x.as_ref().unwrap().1);
    for (raises, front, on_screen) in [(1, &second, &second_on_screen), (2, &first, &first_on_screen)] {
        app.on_x("xdotool", &["windowfocus", "--sync", on_screen]);
        app.until("the window has the keyboard", |s| s["window"]["id"] == *front && s["window"]["focused"] == true);
        assert!(ended(app.start_again()).success());
        let s = app.state();
        assert_eq!((&s["raises"], &s["raised"]), (&json!(raises), front));
        assert_eq!(notices.recv_timeout(WAIT).unwrap(), "remove: ID=\"a launch \\\"again\\\"_TIME1\"");
    }

    let running = app.app.as_ref().unwrap().id() as i32;
    // SAFETY: a plain signal to the app this check started.
    unsafe { libc::kill(running, libc::SIGSTOP) };
    let again = app.start_again();
    let window = wait_until(WAIT, "the window that says it isn't answering", || {
        let (_, display) = app.own_x.as_ref().unwrap();
        let pid = again.id().to_string();
        let found = Command::new("xdotool")
            .args(["search", "--onlyvisible", "--all", "--pid", &pid, "--name", "^Yori$"])
            .env_clear()
            .env("DISPLAY", display)
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        let found = String::from_utf8_lossy(&found.stdout).trim().to_string();
        if found.is_empty() {
            Err(Seen(std::fs::read_to_string(app.root.join("again.log")).unwrap()))
        } else {
            Ok(found)
        }
    });
    app.on_x("xdotool", &["windowfocus", "--sync", &window]);
    app.on_x("xdotool", &["key", "Escape"]);
    assert_eq!(ended(again).code(), Some(1));
    let said = std::fs::read_to_string(app.root.join("again.log")).unwrap();
    assert!(said.contains("Yori is already running, but it isn't answering."), "{said}");
    // SAFETY: as above.
    unsafe { libc::kill(running, libc::SIGCONT) };
    let s = app.state();

    // It stays a while for the program that won't stop.
    let before = shown(&s)[0]["terminal"].clone();
    app.run("pane.split-down");
    app.until("two panes running", |s| {
        shown(s).len() == 2 && focused(s).is_some_and(|p| p["state"] == "running" && shows(p, "$"))
    });
    app.type_text("trap '' HUP TERM; echo stubborn-$((40+2)); while :; do sleep 0.2; done\n");
    app.until("the program that won't stop", |s| focused(s).is_some_and(|p| shows_line(p, "stubborn-42")));
    app.run("pane.close");
    assert_eq!(app.ask(json!({"cmd": "quit"}))["ok"], true);
    let r = app.ask(json!({"cmd": "raise"}));
    assert_eq!((&r["ok"], &r["closing"]), (&json!(false), &json!(true)), "{r}");
    let again = app.start_again();
    std::fs::write(app.root.join("app.pid"), again.id().to_string()).unwrap();
    let first = app.app.replace(again).unwrap();
    assert!(ended(first).success());
    wait_until(APP_START, "the second start's socket", || {
        UnixStream::connect(app.socket()).map(|_| ()).map_err(|_| ())
    });
    let s = app.until("the second start's window", |s| shown(s).iter().any(|p| p["state"] == "running"));
    assert_eq!((shown(&s).len(), &shown(&s)[0]["terminal"]), (1, &before));
    assert_eq!(s["raises"], 0, "another app than the first");
}

/// A window's close leaves a shared session's terminal running that somebody
/// else is on, and no pane on it: it stays closed, in this run and the next,
/// and the terminal can be opened again from its session.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn shared_session_closed() {
    let mut app = Smoke::new("shared_session_closed");
    app.until_ready();
    let kept = shown(&app.state())[0]["terminal"].clone();
    app.run("window.new");
    let s = app.until("a second window's terminal", |s| {
        s["windows"].as_array().unwrap().len() == 2
            && focused(s).is_some_and(|p| p["state"] == "running" && shows(p, "$"))
    });
    let p = focused(&s).unwrap();
    let (terminal, session) = (p["terminal"].as_str().unwrap().to_string(), p["session"].as_str().unwrap().to_string());
    let shared = yori_client::SessionId::new(session.clone());
    let (kai, here) = app.add_member_here("kai", &shared, yori_client::Role::Viewer);
    let _watching = app.peers[kai].watch_on(&here, &TerminalId::new(&terminal), true);
    app.until("the watcher", |s| focused(s).is_some_and(|p| p["others"] == 1));
    let client = app.client();
    let has_tabs =
        |client: &Client| client.sessions_now().iter().find(|s| s.id == shared).map(|s| !s.structure.tabs.is_empty());
    assert_eq!(has_tabs(&client), Some(true), "its machine keeps its tabs");
    // A run that finds it shared, not the one that gave it its first tabs.
    app.quit();
    app.launch();
    app.until("the second window again, in front", |s| {
        s["windows"].as_array().unwrap().len() == 2
            && focused(s).is_some_and(|p| p["terminal"] == terminal.as_str() && p["state"] == "running")
    });

    app.run("window.close");
    wait_until(WAIT, "the session to have no tabs", || match has_tabs(&client) {
        Some(false) => Ok(()),
        other => Err(Seen(format!("{other:?}"))),
    });
    let only_the_first = |app: &Smoke, when: &str| {
        let s = app.until_settled();
        let terminals: Vec<&Value> = s["panes"].as_array().unwrap().iter().map(|p| &p["terminal"]).collect();
        assert_eq!(terminals, [&kept], "{when}: {}", summary(&s));
        assert_eq!(has_tabs(&client), Some(false), "{when}");
    };
    only_the_first(&app, "once closed");
    app.still_runs(&terminal);

    app.quit();
    app.launch();
    app.until("the first window again", |s| shown(s).iter().any(|p| p["state"] == "running"));
    only_the_first(&app, "at the next launch");
    let r = app.try_run("session.open", &[&session]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("the terminal opened again", |s| {
        focused(s).is_some_and(|p| p["terminal"] == terminal.as_str() && p["state"] == "running")
    });
}

/// A close the app is killed in the middle of is finished at the next
/// launch: the program, which won't stop when asked, still runs when the app
/// dies, and its pane never comes back.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn unfinished_close() {
    let mut app = Smoke::new("unfinished_close");
    app.until_ready();
    app.run("pane.split-down");
    let s = app.until("two panes running", |s| {
        shown(s).len() == 2 && focused(s).is_some_and(|p| p["state"] == "running" && shows(p, "$"))
    });
    let closed = focused(&s).unwrap()["terminal"].as_str().unwrap().to_string();
    app.type_text("trap '' HUP TERM; echo stubborn-$((40+2)); while :; do sleep 0.2; done\n");
    app.until("the program that won't stop", |s| focused(s).is_some_and(|p| shows_line(p, "stubborn-42")));
    app.run("pane.close");
    let path = app.app_home.join("window-state.json");
    let closing = || -> Value { serde_json::from_str::<Value>(&std::fs::read_to_string(&path).unwrap()).unwrap() };
    wait_until(WAIT, "the close to be saved", || {
        let saved = closing();
        if saved["closing"][0]["terminal"] == closed.as_str() { Ok(()) } else { Err(Seen(saved.to_string())) }
    });
    let mut child = app.app.take().expect("the app runs");
    child.kill().unwrap();
    child.wait().unwrap();
    let client = app.client();
    let listed = |client: &Client| {
        client.sessions_now().iter().flat_map(|s| s.terminals.iter()).any(|t| t.id.as_str() == closed)
    };
    assert!(listed(&client), "the app died before it was done");

    app.launch();
    let s = app.until("the pane that wasn't closed", |s| shown(s).iter().any(|p| p["state"] == "running"));
    assert_eq!(shown(&s).len(), 1, "{}", summary(&s));
    wait_until(WAIT, "the terminal to be ended and removed", || {
        let s = app.state();
        assert!(shown(&s).iter().all(|p| p["terminal"] != closed.as_str()), "{}", summary(&s));
        if listed(&client) { Err(Seen(summary(&s))) } else { Ok(()) }
    });
    wait_until(WAIT, "the close to be forgotten", || {
        let saved = closing();
        if saved.get("closing").is_none() { Ok(()) } else { Err(Seen(saved.to_string())) }
    });
    assert_eq!(shown(&app.state()).len(), 1);
}

/// Focus: with the window focused the cursor blinks (the default setting),
/// a frame each half-blink; it stops, on, once there's been no output or
/// input for a while (30 s, on the short timers 2.5 s), and nothing more
/// is drawn; a key starts it again, and its echo is drawn and timed.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn focus() {
    let app = Smoke::with_settings("focus", None, (960.0, 640.0), &[]);
    let id = app.until_ready()["focus"].as_str().unwrap().to_string();
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("the cursor blinking", |s| s["window"]["cursor_blink"]["blinking"] == true);
    let (mut on, mut off) = (false, false);
    let started = Instant::now();
    let frames = app.state()["perf"]["frames"].as_u64().unwrap();
    while !(on && off) {
        let s = app.state();
        on |= s["window"]["cursor_blink"]["on"] == true;
        off |= s["window"]["cursor_blink"]["on"] == false;
        assert!(started.elapsed() < WAIT, "the cursor never blinked");
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(app.state()["perf"]["frames"].as_u64().unwrap() > frames, "the blink was drawn");
    // No output or input: it stops, on, and nothing more is drawn.
    app.until("the blink stopped, the cursor on", |s| {
        s["window"]["cursor_blink"]["blinking"] == false && s["window"]["cursor_blink"]["on"] == true
    });
    // Once the frame with the cursor on has been drawn, and no timer is
    // left to wake the window.
    let settled = app.until_settled();
    app.drawn_since(&settled, Duration::from_millis(1200), "after the blink stopped");
    // A key: blinking again, and its echo drawn and timed.
    let keys = app.state()["perf"]["key_ms"]["keys"].as_u64().unwrap_or(0);
    app.type_text("x");
    app.until("the echo drawn and timed, blinking again", |s| {
        s["window"]["cursor_blink"]["blinking"] == true
            && s["perf"]["key_ms"]["keys"].as_u64().is_some_and(|n| n > keys)
            && pane(s, &id).is_some_and(|p| drawn(p).iter().any(|r| r.ends_with("$ x")))
    });
}

/// Restart: `yori restart` on the scratch daemon; the pane carries on with
/// the same terminal, its screen and its scrollback.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn restart() {
    let app = Smoke::new("restart");
    let id = app.until_ready()["focus"].as_str().unwrap().to_string();
    app.type_text("seq 1 100\n");
    let s = app.until("100 lines", |s| pane(s, &id).is_some_and(|p| drew_line(p, "100")));
    let terminal = pane(&s, &id).unwrap()["terminal"].clone();
    let daemon = app.daemon().expect("a daemon runs");
    let mut restart = Command::new(yori())
        .arg("restart")
        .env_clear()
        .envs(app.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("running yori restart");
    let status = wait_until(PROCESS_WAIT, "yori restart to finish", || restart.try_wait().unwrap().ok_or(()));
    assert!(status.success(), "yori restart: {status}");
    assert_ne!(app.daemon(), Some(daemon), "a new daemon took over");
    let s = app.until("the pane back on its terminal", |s| {
        pane(s, &id).is_some_and(|p| p["state"] == "running" && p["terminal"] == terminal && drew_line(p, "100"))
    });
    // Its scrollback is still there: the view scrolled to the top shows the first lines.
    let r = rect(&pane(&s, &id).unwrap()["rect"]);
    app.input(json!([{"type": "scroll", "x": r.0 + r.2 / 2.0, "y": r.1 + r.3 / 2.0, "rows": -500}]));
    app.until("the first lines, from before the restart", |s| pane(s, &id).is_some_and(|p| drew_line(p, "1")));
    app.type_text("echo after $((1+1))\n");
    app.until("typing carries on", |s| pane(s, &id).is_some_and(|p| drew_line(p, "after 2")));
}

/// What the install recipe and the window say when the app running is an
/// older build than the one installed.
const NEW_BUILD: &str = "quit and reopen Yori to use the new build";

/// Where the install recipe puts the app in the trial folder `root`: the
/// binary beside `yori` on Linux, the bundle's on the Mac.
fn installed_app(root: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        root.join("Applications/Yori.app/Contents/MacOS/yori-app")
    } else {
        root.join("bin/yori-app")
    }
}

/// The names in `dir` that the recipe's atomic writes would leave if they
/// stopped half way: its temporary files' names start with a dot.
fn leftovers(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// The width and height a PNG file says it has.
fn png_size(path: &Path) -> (u32, u32) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "{} isn't a PNG", path.display());
    let be = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    (be(16), be(20))
}

/// What the install recipe put in the trial folder `root` besides `yori`: on
/// Linux the app beside it, its launcher and icons in the XDG data folder;
/// on the Mac the bundle, signed ad hoc. Nothing half written is left.
fn assert_installed(root: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    let bin = root.join("bin");
    let app = installed_app(root);
    let mode = std::fs::metadata(&app).unwrap_or_else(|e| panic!("{}: {e}", app.display())).permissions().mode();
    assert_eq!(mode & 0o777, 0o755, "{}", app.display());
    assert_eq!(leftovers(&bin), Vec::<String>::new(), "in {}", bin.display());
    if cfg!(target_os = "macos") {
        let apps = root.join("Applications");
        let bundle = apps.join("Yori.app");
        let plist = std::fs::read_to_string(bundle.join("Contents/Info.plist")).unwrap();
        let yori_bin = format!("<key>YORI_APP_YORI</key>\n\t\t<string>{}</string>", bin.join("yori").display());
        assert!(plist.contains(&yori_bin), "LSEnvironment names the yori installed with it:\n{plist}");
        for key in ["CFBundleExecutable", "CFBundleIdentifier", "CFBundleIconFile", "CFBundleShortVersionString"] {
            assert!(plist.contains(&format!("<key>{key}</key>")), "Info.plist has no {key}:\n{plist}");
        }
        assert!(plist.contains("<string>yori-app</string>"), "{plist}");
        let icns = std::fs::read(bundle.join("Contents/Resources/Yori.icns")).unwrap();
        assert!(icns.starts_with(b"icns"), "Yori.icns isn't an icon file");
        assert_eq!(leftovers(&apps), Vec::<String>::new(), "in {}", apps.display());
        let verify = Command::new("/usr/bin/codesign").args(["--verify", "--strict"]).arg(&bundle).output().unwrap();
        assert!(verify.status.success(), "codesign --verify: {}", String::from_utf8_lossy(&verify.stderr));
        let shown = Command::new("/usr/bin/codesign").arg("-dv").arg(&bundle).output().unwrap();
        let shown = String::from_utf8_lossy(&shown.stderr);
        assert!(shown.contains("Signature=adhoc"), "signed ad hoc: {shown}");
    } else {
        assert!(!root.join("Applications").exists(), "no bundle on Linux");
        let data = root.join("data");
        let desktop = std::fs::read_to_string(data.join("applications/yori.desktop")).unwrap();
        for line in [
            "[Desktop Entry]".to_string(),
            "Type=Application".to_string(),
            "Name=Yori".to_string(),
            format!("Exec=env YORI_APP_YORI={} {}", bin.join("yori").display(), app.display()),
            format!("TryExec={}", app.display()),
            "Icon=yori".to_string(),
            "StartupNotify=true".to_string(),
            "StartupWMClass=yori".to_string(),
        ] {
            assert!(desktop.lines().any(|l| l == line), "yori.desktop has no `{line}`:\n{desktop}");
        }
        assert_eq!(png_size(&data.join("icons/hicolor/256x256/apps/yori.png")), (256, 256));
        assert_eq!(png_size(&data.join("icons/hicolor/512x512/apps/yori.png")), (512, 512));
        let svg = std::fs::read_to_string(data.join("icons/hicolor/scalable/apps/yori.svg")).unwrap();
        assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"), "{svg}");
        for dir in
            ["applications", "icons/hicolor/256x256/apps", "icons/hicolor/512x512/apps", "icons/hicolor/scalable/apps"]
        {
            assert_eq!(leftovers(&data.join(dir)), Vec::<String>::new(), "in {dir}");
        }
    }
}

/// The file `path` names now: its device and inode.
fn file_id(path: &Path) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt as _;
    let m = std::fs::metadata(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    (m.dev(), m.ino())
}

/// Install: the install recipe
/// (as `just install` runs it) as a trial install
/// into the check's own folders (`Smoke::install`). Installed with nothing
/// running, the app is launched from what was installed with what its
/// launcher sets, `YORI_APP_YORI`, and finds the `yori` installed with it;
/// neither that nor `YORI_BIN` reaches its terminals. Installed again while it
/// runs: the app carries on from the old binary or bundle, the recipe and the
/// window's footer say to quit and reopen, and its panes carry on across the
/// daemon's restart, onto one daemon, never two. Quit and reopened from the new
/// build, its layout is back with every terminal still running.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn install() {
    let mut app = Smoke::unlaunched("install");
    let root = app.root.clone();
    let said = app.install();
    assert!(said.contains("installed"), "{said}");
    assert!(!said.contains(NEW_BUILD), "no app was running:\n{said}");
    assert_installed(&root);
    let installed = installed_app(&root);
    // As its launcher (or bundle) starts it.
    app.env.retain(|(k, _)| k != "YORI_BIN");
    app.env.push(("YORI_APP_YORI".into(), root.join("bin/yori").display().to_string()));
    app.binary = installed.clone();
    app.launch();
    let s = app.until_ready();
    assert!(s["footer"].is_null(), "{}", s["footer"]);
    // (By the folder's own name: the Mac may show /tmp as /private/tmp.)
    let installed_yori = format!("{}/bin/yori daemon", root.file_name().unwrap().to_string_lossy());
    let daemon_runs = app.daemon().and_then(command_line);
    assert!(
        daemon_runs.as_deref().is_some_and(|c| c.contains(&installed_yori)),
        "the daemon runs the yori installed with the app: {daemon_runs:?}"
    );
    app.type_text("echo \"[${YORI_BIN-none}][${YORI_APP_YORI-none}]\"\n");
    app.until("neither variable in the terminal", |s| focused(s).is_some_and(|p| shows_line(p, "[none][none]")));
    app.type_text("echo before $((40+2))\n");
    app.until("the first pane's answer", |s| focused(s).is_some_and(|p| shows_line(p, "before 42")));
    app.run("pane.split-right");
    let s = app.until("two panes running", |s| {
        shown(s).len() == 2 && shown(s).iter().all(|p| p["state"] == "running" && shows(p, "$"))
    });
    let terminals: Vec<String> = shown(&s).iter().map(|p| p["terminal"].as_str().unwrap().to_string()).collect();
    let old = file_id(&installed);
    let daemon = app.daemon().expect("the app started a daemon");

    let said = app.install();
    assert!(said.contains(NEW_BUILD), "the app runs, so the recipe says to quit and reopen:\n{said}");
    assert_installed(&root);
    assert_ne!(file_id(&installed), old, "a new build was installed");
    // The app runs on, from the old build, onto the restarted daemon.
    assert!(app.app.as_mut().unwrap().try_wait().unwrap().is_none(), "the install stopped the app");
    let s = app.until("the note in the footer, both panes back", |s| {
        s["footer"] == NEW_BUILD
            && s["daemon"]["state"] == "connected"
            && shown(s).iter().filter(|p| p["state"] == "running").count() == 2
    });
    let after: Vec<String> = shown(&s).iter().map(|p| p["terminal"].as_str().unwrap().to_string()).collect();
    assert_eq!(after, terminals, "the same terminals");
    let restarted = app.daemon().expect("a daemon runs");
    assert_ne!(restarted, daemon, "the install restarted the daemon");
    app.type_text("echo after $((1+1))\n");
    app.until("typing carries on in the old app", |s| focused(s).is_some_and(|p| shows_line(p, "after 2")));
    #[cfg(target_os = "linux")]
    assert_eq!(app.daemons(), vec![restarted], "one daemon, never a second");

    // Quit and reopen: the new build, the layout back, every terminal running.
    app.quit();
    app.launch();
    let s = app.until("the layout back, both attached", |s| {
        shown(s).len() == 2 && shown(s).iter().all(|p| p["state"] == "running")
    });
    let reopened: Vec<String> = shown(&s).iter().map(|p| p["terminal"].as_str().unwrap().to_string()).collect();
    assert_eq!(reopened, terminals, "the same terminals in the same places");
    assert!(s["footer"].is_null(), "the new build runs: {}", s["footer"]);
    let second = shown(&s)[1]["id"].as_str().unwrap().to_string();
    app.until("the second pane's screen as it was", |s| pane(s, &second).is_some_and(|p| shows_line(p, "after 2")));
    for terminal in &terminals {
        app.still_runs(terminal);
    }
    assert_eq!(app.daemon(), Some(restarted), "the same daemon");
}

/// Not installed: with no `yori` in `YORI_BIN`,
/// `~/.local/bin` or the login shell's `PATH`, the window says so and how
/// to fix it in place of the panes, and starts nothing; once `yori` is in
/// `~/.local/bin` and the window gains focus, it starts the daemon and
/// opens a terminal.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn not_installed() {
    let mut app = Smoke::unlaunched("not_installed");
    app.env.retain(|(k, _)| k != "YORI_BIN");
    // `sh -l` takes its PATH from /etc/profile, which adds /usr/local/bin
    // and the like: no `yori` there either, as the login shell itself says.
    for dir in ["/usr/bin", "/bin", "/usr/local/bin"] {
        assert!(!Path::new(dir).join("yori").exists(), "this check needs no `yori` in {dir}");
    }
    let login = Command::new("/bin/sh")
        .args(["-l", "-c", "command -v yori"])
        .env_clear()
        .envs(app.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        !login.status.success(),
        "this check needs no `yori` on the login shell's PATH: {}",
        String::from_utf8_lossy(&login.stdout)
    );
    app.launch();
    let s = app.until("the window saying `yori` isn't installed", |s| s["daemon"]["state"] == "unavailable");
    assert_eq!(s["daemon"]["error"], "`yori` isn't installed: run `just install`");
    assert!(s["tabs"].as_array().is_some_and(|t| t.is_empty()), "{}", s["tabs"]);
    assert!(app.daemon().is_none(), "a daemon started");
    let bin = app.root.join("h/.local/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::copy(yori(), bin.join("yori")).unwrap();
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until_ready();
    assert!(app.daemon().is_some(), "the app started no daemon");
}

/// Shots for a pull request, into the folder
/// `YORI_SMOKE_SHOTS` names; does nothing without it. `workspace.png`: two
/// terminals, a server's log and an agent at work, typed out in colour;
/// `colours.png`: the 256 colours, `ls --color` and the test screen.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn shots() {
    let Some(dir) = std::env::var_os("YORI_SMOKE_SHOTS").map(PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let app = Smoke::with_settings("shots", Some("cursor_blink = false\n"), (1440.0, 900.0), &[]);
    let first = app.until_ready()["focus"].as_str().unwrap().to_string();
    // The look's terminals, in Yori Dark's palette: INFO green, WARN yellow, failures bright red.
    app.write_home(
        "api.sh",
        b"printf '\\033]2;cargo run\\007\\033[2J\\033[H'\n\
          printf '$ cargo run --bin api\\n   Compiling api v0.4.2\\n    Finished dev profile in 6.21s\\n     Running target/debug/api\\n'\n\
          printf '\\033[32mINFO\\033[m  listening on 0.0.0.0:8080\\n'\n\
          printf '\\033[32mINFO\\033[m  GET  /health        200  0.4ms\\n'\n\
          printf '\\033[32mINFO\\033[m  POST /v1/sessions   201  12ms\\n'\n\
          printf '\\033[33mWARN\\033[m  token near expiry user=42\\n'\n\
          printf '\\033[32mINFO\\033[m  GET  /v1/me          200  3ms\\n'\n\
          exec cat >/dev/null\n",
    );
    app.write_home(
        "agent.sh",
        "printf '\\033]2;refactor auth\\007\\033[2J\\033[H'\n\
          printf '\u{203A} Move token refresh into the session store\\n  and keep the old endpoint working.\\n\\n'\n\
          printf '  Reading src/auth/refresh.rs\\n  Reading src/session/store.rs\\n'\n\
          printf '  Editing src/session/store.rs  \\033[32m+48\\033[m \\033[91m-12\\033[m\\n  Running cargo test auth::\\n\\n'\n\
          printf '\\033[32mtest auth::refresh_keeps_old_route ... ok\\033[m\\n'\n\
          printf '\\033[32mtest auth::expired_token_is_renewed ... ok\\033[m\\n'\n\
          printf '\\033[91mtest auth::revoked_session_rejects ... FAILED\\033[m\\n\\n  Looking at the failure\u{2026}\\n'\n\
          exec cat >/dev/null\n"
            .as_bytes(),
    );
    app.type_text("clear; sh api.sh\n");
    app.run("pane.split-right");
    let s = app.until("a second pane at a prompt", |s| {
        shown(s).len() == 2 && focused(s).is_some_and(|p| p["id"] != first.as_str() && shows(p, "$"))
    });
    let second = s["focus"].as_str().unwrap().to_string();
    app.type_text("clear; sh agent.sh\n");
    app.input(json!([{"type": "focus", "focused": true}]));
    app.until("both terminals drawn", |s| {
        pane(s, &first).is_some_and(|p| drawn(p).iter().any(|r| r.starts_with("INFO  GET  /v1/me")))
            && pane(s, &second).is_some_and(|p| drawn(p).iter().any(|r| r.ends_with("failure\u{2026}")))
    });
    let r = app.ask(json!({"cmd": "shot", "path": dir.join("workspace.png")}));
    assert_eq!(r["ok"], true, "{r}");

    // The colours: the 256 (numbered), a true-colour ramp, `ls --color`
    // of a folder of every kind, and the test screen.
    let mut colours = String::from("printf '\\033[2J\\033[H'\n");
    colours.push_str("i=0; while [ $i -lt 16 ]; do printf '\\033[48;5;%dm %3d \\033[m' $i $i; i=$((i+1)); [ $i = 8 ] && echo; done; echo\n");
    // The cube in rows of 18, its brighter half numbered in black; then the greys.
    colours.push_str(
        "i=16; while [ $i -lt 232 ]; do f=15; [ $(( ((i-16)/6) % 6 )) -ge 3 ] && f=0; \
         printf '\\033[38;5;%d;48;5;%dm%4d\\033[m' $f $i $i; i=$((i+1)); [ $(( (i-16) % 18 )) = 0 ] && echo; done\n",
    );
    colours.push_str(
        "i=232; while [ $i -lt 256 ]; do f=15; [ $i -ge 244 ] && f=0; \
         printf '\\033[38;5;%d;48;5;%dm%4d\\033[m' $f $i $i; i=$((i+1)); [ $i = 244 ] && echo; done; echo\n",
    );
    colours.push_str(
        "i=0; while [ $i -lt 72 ]; do r=$((255 - i*255/71)); g=$((i*255/71)); b=$((128 + i*127/71)); \
         printf '\\033[48;2;%d;%d;%dm \\033[m' $r $g $b; i=$((i+1)); done\n",
    );
    colours.push_str("exec cat >/dev/null\n");
    app.write_home("colours.sh", colours.as_bytes());
    let demo = app.root.join("h").join("demo");
    std::fs::create_dir_all(demo.join("src")).unwrap();
    std::fs::create_dir_all(demo.join("target")).unwrap();
    for (name, body) in
        [("Cargo.toml", "x"), ("README.md", "x"), ("notes.txt", "x"), ("logo.png", "x"), ("backup.tar.gz", "x")]
    {
        std::fs::write(demo.join(name), body).unwrap();
    }
    std::fs::write(demo.join("run.sh"), "#!/bin/sh\n").unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(demo.join("run.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink("README.md", demo.join("latest")).unwrap();
    std::os::unix::fs::symlink("gone", demo.join("broken")).unwrap();
    app.write_home("screen.txt", TEST_SCREEN.trim_start_matches("\x1b[2J\x1b[H").as_bytes());
    app.key("cmd-t");
    let s = app.until("a new tab at a prompt", |s| {
        s["tabs"].as_array().is_some_and(|t| t.len() == 2) && focused(s).is_some_and(|p| shows(p, "$"))
    });
    let top = s["focus"].as_str().unwrap().to_string();
    app.type_text("clear; sh colours.sh\n");
    app.run("pane.split-down");
    app.until("a pane below at a prompt", |s| {
        shown(s).len() == 2 && focused(s).is_some_and(|p| p["id"] != top.as_str() && shows(p, "$"))
    });
    app.type_text("clear; cd demo; ls --color=always -AF; cd; cat screen.txt\n");
    app.until("the colours and the listing drawn", |s| {
        shown(s).iter().any(|p| drawn(p).iter().any(|r| r.starts_with("     \u{2514}")))
            && shown(s).iter().any(|p| drawn(p).iter().any(|r| r.contains(" 255")))
    });
    let r = app.ask(json!({"cmd": "shot", "path": dir.join("colours.png")}));
    assert_eq!(r["ok"], true, "{r}");

    // Jump anywhere, the settings tab, and Yori Light.
    let shot = |name: &str| {
        let r = app.ask(json!({"cmd": "shot", "path": dir.join(name)}));
        assert_eq!(r["ok"], true, "{r}");
    };
    app.run("tab.select-1");
    app.until("the first tab", |s| s["active_tab"] == s["tabs"][0]["id"]);
    app.key("cmd-k");
    app.until("Jump anywhere open", |s| s["jump"].is_object());
    shot("jump.png");
    app.type_text("sp");
    app.until("the query", |s| s["jump"]["query"] == "sp");
    shot("jump-query.png");
    app.key("escape");
    app.run("settings.open");
    app.until("the settings tab", |s| s["settings"]["tab"].is_string() && s["focus"] == s["settings"]["tab"]);
    shot("settings.png");
    let r = app.try_run("theme.switch", &["light"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("Yori Light", |s| s["theme"]["name"] == "Yori Light");
    shot("settings-light.png");
    app.run("tab.select-1");
    app.until("the first tab", |s| s["active_tab"] == s["tabs"][0]["id"]);
    shot("workspace-light.png");
    app.key("cmd-k");
    app.until("Jump anywhere open", |s| s["jump"].is_object());
    shot("jump-light.png");
    app.key("escape");
    // The settings tab opened after the first: the colours are the third.
    app.run("tab.select-3");
    app.until("the colours' tab", |s| s["active_tab"] == s["tabs"][2]["id"]);
    shot("colours-light.png");
}

/// The other half of [`a_check_killed_midway_leaves_nothing_behind`]: a
/// check that opens the app and then waits to be killed. Does nothing
/// unless that test runs it.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn killed_midway_helper() {
    let Some(report) = std::env::var_os("YORI_SMOKE_KILLED_REPORT") else { return };
    let mut app = Smoke::new("killed-midway");
    app.until_ready();
    app.start_elsewhere(Size::new(80, 24));
    let pid = app.app.as_ref().unwrap().id();
    let daemon = app.daemon().unwrap();
    std::fs::write(&report, format!("{}\n{pid}\n{daemon}\n", app.root.display())).unwrap();
    loop {
        std::thread::park();
    }
}

/// A check killed midway leaves no app, daemon or holder behind, and no
/// scratch folder: its watchdog stops them.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn a_check_killed_midway_leaves_nothing_behind() {
    // Its turn, which its helper runs in (so a check running alone never
    // has the helper's app beside it), then a slot for the helper's
    // window: on Wayland the helper is given this slot's compositor, where
    // this check has no window of its own.
    let _turn = Turn::take();
    let slot = take_slot();
    let report = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("killed-midway-{}", std::process::id()));
    let _ = std::fs::remove_file(&report);
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "killed_midway_helper", "--nocapture"])
        .env("YORI_SMOKE_KILLED_REPORT", &report)
        .env("YORI_SMOKE_KILLED_SLOT", slot.0.to_string())
        // Built here, before the clock starts: the helper never builds it.
        .env("YORI_BIN", yori())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    let said = loop {
        let said = std::fs::read_to_string(&report).unwrap_or_default();
        if said.lines().count() == 3 {
            break said;
        }
        if started.elapsed() >= 2 * WAIT {
            // Not left parked: its watchdog then stops its app, daemon and
            // holders, as when it's killed below.
            let _ = child.kill();
            let _ = child.wait();
            panic!("the helper check didn't open its app");
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let _ = std::fs::remove_file(&report);
    let lines: Vec<&str> = said.lines().collect();
    let root = PathBuf::from(lines[0]);
    let mut pids: Vec<u32> = vec![lines[1].parse().unwrap(), lines[2].parse().unwrap()];
    let holders = std::fs::read_dir(root.join("home/holders")).unwrap();
    pids.extend(holders.filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".sock")?.parse::<u32>().ok()));
    assert!(pids.len() >= 3, "no holder to watch: {pids:?}");
    child.kill().unwrap();
    child.wait().unwrap();
    let alive = |pid: &u32| runs(*pid);
    wait_until(WAIT, "nothing left behind", || {
        if pids.iter().any(alive) || root.exists() {
            let left = pids.iter().filter(|p| alive(p)).collect::<Vec<_>>();
            Err(Seen(format!("left behind: {left:?}; {} exists: {}", root.display(), root.exists())))
        } else {
            Ok(())
        }
    });
}

// ---- input ----

/// The program the input checks read bytes with: its terminal in raw mode
/// (no echo, no signals, no flow control), the modes `$3` asks for, then
/// exactly `$1` bytes into a file, renamed when complete; then the modes
/// put back, what `$4` asks for printed, and the terminal sane again.
const KEYS_SH: &str = "n=$1; token=$2\n\
stty raw -echo\n\
printf \"$3\"\n\
printf 'READY-%s\\r\\n' \"$token\"\n\
head -c \"$n\" > k.tmp\n\
mv k.tmp k.bin\n\
printf '\\033[?1l\\033>\\033[?1000l\\033[?1006l\\033[?2004l\\033[?1004l\\033[<u'\n\
printf \"$4\"\n\
stty sane\n\
echo \"DONE-$token\"\n";

/// A key as `keys.toml` writes it.
fn key(k: &str) -> Value {
    json!({"type": "key", "key": k})
}

/// Bytes as hex, for a failure message that shows them.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
}

/// Send `cases`' keys to a program reading in raw mode with `setup`'s
/// modes, and check it read exactly every case's bytes, in order.
fn keys_read(app: &Smoke, setup: &str, cases: &[(Value, &[u8])]) {
    let want: Vec<u8> = cases.iter().flat_map(|(_, b)| b.iter().copied()).collect();
    let events: Vec<Value> = cases.iter().map(|(e, _)| e.clone()).collect();
    let got = app.bytes_read(setup, want.len(), || {
        // In a few batches, as a person types: each answered before the next.
        for chunk in events.chunks(8) {
            app.input(Value::from(chunk.to_vec()));
        }
    });
    if got != want {
        let mut at = 0;
        let mut report = String::new();
        for (event, bytes) in cases {
            let end = (at + bytes.len()).min(got.len());
            let seen = &got[at.min(got.len())..end];
            if seen != *bytes {
                report.push_str(&format!("  {event}: wanted {} got {}\n", hex(bytes), hex(seen)));
            }
            at += bytes.len();
        }
        panic!("the program read\n  {}\nnot\n  {}\nfirst differences:\n{report}", hex(&got), hex(&want));
    }
}

/// Keys reach the program exactly as a terminal sends them:
/// every Ctrl+letter, every Ctrl+number, Ctrl with the keys that have
/// classic bytes, the named keys, Alt (Option as Alt on the
/// Mac) as ESC and the key; application cursor keys when the program asks
/// for them; the progressive keyboard protocol's codes when it asks for
/// those; an unbound ⌘ key and a release reach nothing.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn keys_reach_program() {
    let app = Smoke::new("keys-reach-program");
    app.until_ready();
    let letters: Vec<(Value, Vec<u8>)> =
        ('a'..='z').enumerate().map(|(i, c)| (key(&format!("ctrl-{c}")), vec![i as u8 + 1])).collect();
    let numbers: [&[u8]; 10] = [b"0", b"1", &[0], &[0x1b], &[0x1c], &[0x1d], &[0x1e], &[0x1f], &[0x7f], b"9"];
    let mut cases: Vec<(Value, &[u8])> = letters.iter().map(|(e, b)| (e.clone(), b.as_slice())).collect();
    cases.extend(numbers.iter().enumerate().map(|(n, b)| (key(&format!("ctrl-{n}")), *b)));
    cases.extend([
        (key("ctrl-["), &b"\x1b"[..]),
        (key("ctrl-]"), b"\x1d"),
        (key("ctrl-\\"), b"\x1c"),
        (key("ctrl-space"), b"\x00"),
        (key("ctrl-enter"), b"\r"),
        (key("ctrl-tab"), b"\t"),
        (key("a"), b"a"),
        (key("shift-a"), b"A"),
        (key("1"), b"1"),
        (key("enter"), b"\r"),
        (key("tab"), b"\t"),
        (key("shift-tab"), b"\x1b[Z"),
        (key("backspace"), b"\x7f"),
        (key("escape"), b"\x1b"),
        (key("up"), b"\x1b[A"),
        (key("down"), b"\x1b[B"),
        (key("right"), b"\x1b[C"),
        (key("left"), b"\x1b[D"),
        (key("home"), b"\x1b[H"),
        (key("end"), b"\x1b[F"),
        (key("pageup"), b"\x1b[5~"),
        (key("pagedown"), b"\x1b[6~"),
        (key("delete"), b"\x1b[3~"),
        (key("f1"), b"\x1bOP"),
        (key("f5"), b"\x1b[15~"),
        (key("f12"), b"\x1b[24~"),
        (key("ctrl-up"), b"\x1b[1;5A"),
        // Ctrl+Shift with keys no app key uses reaches the program, on
        // Linux too, where Ctrl+Shift is the app's ⌘.
        (key("ctrl-shift-left"), b"\x1b[1;6D"),
        (key("ctrl-shift-home"), b"\x1b[1;6H"),
        (key("ctrl-shift-f5"), b"\x1b[15;6~"),
        // A key's release: nothing (no program asked for releases).
        (json!({"type": "key", "key": "a", "action": "release"}), b""),
    ]);
    if cfg!(target_os = "macos") {
        // Option types characters until the setting says otherwise (`layouts`
        // checks the choices); Ctrl+Shift+letter is the letter's control byte;
        // a ⌘ key with no binding reaches nothing.
        cases.extend([
            (json!({"type": "key", "key": "alt-b", "text": "\u{222B}", "unshifted": "b"}), "\u{222B}".as_bytes()),
            (key("ctrl-shift-a"), b"\x01"),
            (key("cmd-e"), b""),
            // The line keys: the shell's
            // Ctrl+A, Ctrl+E and Ctrl+U; the prompt keys move the view only.
            (key("cmd-left"), b"\x01"),
            (key("cmd-right"), b"\x05"),
            (key("cmd-backspace"), b"\x15"),
            (key("cmd-up"), b""),
            (key("cmd-pageup"), b""),
        ]);
    } else {
        // Off the Mac Alt is always Alt. Ctrl+Shift+E has no app
        // binding, so it's the program's: E's control byte;
        // Ctrl+Shift+A selects everything (bound), so nothing is sent.
        cases.extend([
            (key("cmd-e"), &b"\x05"[..]),
            (key("cmd-a"), b""),
            (key("alt-b"), &b"\x1bb"[..]),
            (key("alt-f"), b"\x1bf"),
            (key("alt-shift-b"), b"\x1bB"),
            (key("alt-."), b"\x1b."),
            (json!({"type": "key", "key": "alt-b", "right": ["alt"]}), b"\x1bb"),
            (key("alt-backspace"), b"\x1b\x7f"),
            // The line keys aren't bound off the Mac, nor Ctrl+Shift+Up: the
            // program's.
            (key("ctrl-shift-up"), b"\x1b[1;6A"),
            (key("cmd-alt-up"), b""),
        ]);
    }
    keys_read(&app, "", &cases);

    // The program asks for application cursor keys (DECCKM).
    keys_read(&app, "\\033[?1h", &[(key("up"), b"\x1bOA"), (key("left"), b"\x1bOD"), (key("ctrl-c"), b"\x03")]);
    // It asks for the progressive keyboard protocol: its codes.
    keys_read(
        &app,
        "\\033[>1u",
        &[
            (key("ctrl-c"), b"\x1b[99;5u"),
            (key("escape"), b"\x1b[27u"),
            (key("ctrl-["), b"\x1b[91;5u"),
            (key("a"), b"a"),
        ],
    );
}

/// Layouts: what each layout types reaches the program as
/// typed. The OS's events through `input` first, on every platform: a UK
/// layout's `#` and `£`; AltGr on Linux (`@` and `€` on a German layout);
/// dead keys (é, ü, ñ on US International, ê on French); on the Mac,
/// Option-as-Alt off, left and both. Then on Linux the same through the
/// display server itself, with its real layouts: on X11 an X server of
/// the check's own with `setxkbmap` and `xdotool`, on Wayland a virtual
/// keyboard with each layout's keymap.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn layouts() {
    let app = Smoke::new("layouts");
    app.until_ready();
    let ev = |v: Value| v;
    let mut cases: Vec<(Value, &[u8])> = vec![
        // Dead keys: the accent types nothing; the next key the letter.
        (ev(json!({"type": "key", "code": "Quote", "dead": true})), b""),
        (ev(json!({"type": "key", "key": "e", "text": "é"})), "é".as_bytes()),
        (ev(json!({"type": "key", "key": "shift-'", "dead": true})), b""),
        (ev(json!({"type": "key", "key": "u", "text": "ü"})), "ü".as_bytes()),
        (ev(json!({"type": "key", "key": "shift-`", "dead": true})), b""),
        (ev(json!({"type": "key", "key": "n", "text": "ñ"})), "ñ".as_bytes()),
        (ev(json!({"type": "key", "code": "BracketLeft", "dead": true})), b""),
        (ev(json!({"type": "key", "key": "e", "text": "ê"})), "ê".as_bytes()),
    ];
    if cfg!(target_os = "macos") {
        cases.extend([
            // A UK Mac layout: Option+3 is `#`, with Option-as-Alt off.
            (json!({"type": "key", "key": "alt-3", "text": "#"}), &b"#"[..]),
            (json!({"type": "key", "key": "shift-3", "text": "£"}), "£".as_bytes()),
        ]);
    } else {
        cases.extend([
            // A UK layout: `#` has a key of its own; Shift+3 is `£`.
            (json!({"type": "key", "code": "Backslash", "text": "#", "unshifted": "#"}), &b"#"[..]),
            (json!({"type": "key", "key": "shift-3", "text": "£"}), "£".as_bytes()),
            // AltGr on a German layout: its own level, no modifier.
            (json!({"type": "key", "code": "AltRight"}), b""),
            (json!({"type": "key", "code": "KeyQ", "text": "@", "unshifted": "q"}), b"@"),
            (json!({"type": "key", "code": "KeyE", "text": "€", "unshifted": "e"}), "€".as_bytes()),
            (json!({"type": "key", "code": "AltRight", "action": "release"}), b""),
        ]);
    }
    keys_read(&app, "", &cases);
    drop(app);

    if cfg!(target_os = "macos") {
        option_as_alt_choices();
    } else if std::env::var_os("YORI_SMOKE_WAYLAND").is_some() {
        layouts_on_wayland();
    } else {
        layouts_on_x11();
    }
}

/// The encoder's gaps. Through `input` on every
/// platform: Ctrl with a non-ASCII character sends it as typed outside the
/// progressive protocol (Ctrl+ä, Ctrl+ü on `[`, Ctrl+ö), a Russian
/// layout's Ctrl+С is still ^C, and inside the protocol they're its codes;
/// a key with Super (off the Mac) or ⌘ held that no binding takes reaches
/// nothing and runs nothing; the lock keys reach the encoder (the
/// protocol's lock bits); the keypad types digits with Num Lock on, in
/// application keypad mode too, and its other keys with it off. Then on
/// Linux through the display server itself: Caps Lock and Num Lock
/// toggled with `xdotool` on an X server of the check's own, or locked on
/// the check's virtual keyboard on Wayland, read by the app from XKB's
/// state.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn lock_keys() {
    let app = Smoke::new("lock-keys");
    let s = app.until_ready();
    let panes = shown(&s).len();
    let key_with = |k: &str, text: &str| json!({"type": "key", "key": k, "text": text, "unshifted": text});
    let ctrl_a_umlaut = key_with("ctrl-'", "ä");
    let ctrl_cyrillic_es = key_with("ctrl-c", "с");
    let mut cases: Vec<(Value, &[u8])> = vec![
        (ctrl_a_umlaut.clone(), "ä".as_bytes()),
        (key_with("ctrl-[", "ü"), "ü".as_bytes()),
        (key_with("ctrl-;", "ö"), "ö".as_bytes()),
        (ctrl_cyrillic_es.clone(), b"\x03"),
        // Held with ⌘ or Super, a key no binding takes reaches nothing.
        (json!({"type": "key", "code": "F13", "super": true}), b""),
        (json!({"type": "key", "code": "Numpad1", "text": "1", "super": true}), b""),
    ];
    if !cfg!(target_os = "macos") {
        cases.extend([
            (json!({"type": "key", "key": "b", "super": true}), &b""[..]),
            // Super+Ctrl+Shift+D isn't Ctrl+Shift+D's split.
            (json!({"type": "key", "key": "cmd-d", "super": true}), b""),
        ]);
    }
    cases.push((key("x"), b"x"));
    keys_read(&app, "", &cases);
    // A key held for the program while Super (or ⌘) goes down: its repeats
    // stop, and its release still reaches the program, which asked for
    // releases (flags 1|2|8).
    keys_read(
        &app,
        "\\033[>11u",
        &[
            (key("b"), b"\x1b[98u"),
            (json!({"type": "key", "key": "b", "super": true, "action": "repeat"}), b""),
            (json!({"type": "key", "key": "b", "super": true, "action": "release"}), b"\x1b[98;9:3u"),
        ],
    );
    assert_eq!(shown(&app.state()).len(), panes, "a Super key ran a command");
    let caps_a = json!({"type": "key", "key": "a", "text": "A", "locks": ["caps"]});
    let num_1 = json!({"type": "key", "code": "Numpad1", "text": "1", "unshifted": "1", "locks": ["num"]});
    let num_plus = json!({"type": "key", "code": "NumpadAdd", "text": "+", "unshifted": "+", "locks": ["num"]});
    keys_read(
        &app,
        "\\033=",
        &[
            (num_1.clone(), b"1"),
            (num_plus, b"+"),
            (json!({"type": "key", "code": "NumpadEnd"}), b"\x1b[F"),
            (json!({"type": "key", "code": "NumpadUp"}), b"\x1b[A"),
            (caps_a.clone(), b"A"),
        ],
    );
    keys_read(
        &app,
        "\\033[>9u",
        &[
            (caps_a, b"\x1b[97;65u"),
            (num_1, b"\x1b[57400;129u"),
            (ctrl_a_umlaut, b"\x1b[228;5u"),
            (ctrl_cyrillic_es, b"\x1b[1089;5u"),
        ],
    );
    drop(app);

    if cfg!(target_os = "macos") {
    } else if std::env::var_os("YORI_SMOKE_WAYLAND").is_some() {
        lock_keys_on_wayland();
    } else {
        lock_keys_on_x11();
    }
}

/// Caps Lock and Num Lock toggled for real on an X server of the check's
/// own (`xdotool`): the app reads them from XKB's state. Num Lock starts
/// off there.
#[cfg(not(target_os = "macos"))]
fn lock_keys_on_x11() {
    let app = Smoke::on_own_x11("lock-keys-x11");
    app.until_ready();
    let window = app.on_x("xdotool", &["search", "--sync", "--class", "yori"]);
    let window = window.lines().next().unwrap_or_default().to_string();
    app.on_x("xdotool", &["windowfocus", "--sync", &window]);
    app.until("the window has the keyboard", |s| s["window"]["focused"] == true);
    app.on_x("setxkbmap", &["-layout", "us"]);
    let typed = |setup: &str, keys: &[&str], want: &[u8]| {
        let got = app.bytes_read(setup, want.len(), || {
            let mut args = vec!["key", "--delay", "20"];
            args.extend_from_slice(keys);
            app.on_x("xdotool", &args);
        });
        assert_eq!(got, want, "{setup} {keys:?}: read {} not {}", hex(&got), hex(want));
    };
    // The keypad's 1 with Num Lock off is End, in application keypad mode too.
    typed("\\033=", &["KP_End"], b"\x1b[F");
    app.on_x("xdotool", &["key", "Num_Lock"]);
    typed("\\033=", &["KP_End", "KP_Add"], b"1+");
    typed("\\033[>9u", &["KP_End"], b"\x1b[57400;129u");
    app.on_x("xdotool", &["key", "Num_Lock"]);
    app.on_x("xdotool", &["key", "Caps_Lock"]);
    typed("", &["a"], b"A");
    typed("\\033[>9u", &["a"], b"\x1b[97;65u");
    app.on_x("xdotool", &["key", "Caps_Lock"]);
    typed("\\033[>9u", &["a"], b"\x1b[97u");
}

#[cfg(target_os = "macos")]
fn lock_keys_on_x11() {}

/// Caps Lock and Num Lock locked on the check's virtual keyboard on
/// Wayland, on its compositor of its own (no other check's keys are
/// locked): the app reads them from the compositor's XKB state, through a
/// keyboard of its own on the window's connection.
#[cfg(not(target_os = "macos"))]
fn lock_keys_on_wayland() {
    use keyboard::code::*;
    use keyboard::{Keyboard, LOCK, MOD2};
    let app = Smoke::new("lock-keys-wayland");
    let id = app.until_ready()["focus"].as_str().unwrap().to_string();
    let mut kb =
        Keyboard::new(&app.wayland_socket(), &app.root, "us").unwrap_or_else(|e| panic!("a virtual keyboard: {e}"));
    let started = Instant::now();
    loop {
        kb.tap(&[], 0, E).unwrap();
        let s = app.state();
        if pane(&s, &id).is_some_and(|p| p["rows"].as_array().is_some_and(|r| r.iter().any(|r| r == "$ e"))) {
            break;
        }
        assert!(started.elapsed() < WAIT, "the virtual keyboard's keys never reached the window");
        std::thread::sleep(Duration::from_millis(200));
        app.key("ctrl-u");
    }
    app.key("ctrl-u");
    let mut typed = |locked: u32, setup: &str, taps: &[u32], want: &[u8]| {
        kb.set_locked(locked).unwrap();
        let got = app.bytes_read(setup, want.len(), || {
            for &code in taps {
                kb.tap(&[], 0, code).unwrap();
            }
        });
        assert_eq!(got, want, "locked {locked:#x}, {setup}: read {} not {}", hex(&got), hex(want));
    };
    typed(0, "\\033=", &[KP_1], b"\x1b[F");
    typed(MOD2, "\\033=", &[KP_1, KP_ADD], b"1+");
    typed(MOD2, "\\033[>9u", &[KP_1], b"\x1b[57400;129u");
    typed(LOCK, "", &[A], b"A");
    typed(LOCK, "\\033[>9u", &[A], b"\x1b[97;65u");
    typed(0, "\\033[>9u", &[A], b"\x1b[97u");
}

#[cfg(target_os = "macos")]
fn lock_keys_on_wayland() {}

/// Option-as-Alt's choices on the Mac: `left` makes only the left
/// Option Alt; `both` both.
fn option_as_alt_choices() {
    let option_b = |right: bool| {
        let mut e = json!({"type": "key", "key": "alt-b", "text": "\u{222B}", "unshifted": "b"});
        if right {
            e["right"] = json!(["alt"]);
        }
        e
    };
    let left = Smoke::with_settings("layouts-left", Some("option_as_alt = \"left\"\n"), (960.0, 640.0), &[]);
    left.until_ready();
    keys_read(&left, "", &[(option_b(false), b"\x1bb"), (option_b(true), "\u{222B}".as_bytes())]);
    drop(left);
    let both = Smoke::with_settings("layouts-both", Some("option_as_alt = \"both\"\n"), (960.0, 640.0), &[]);
    both.until_ready();
    keys_read(&both, "", &[(option_b(false), b"\x1bb"), (option_b(true), b"\x1bb")]);
}

/// The X11 layouts, typed as real key events on an X server of the
/// check's own: Ctrl, Alt and Escape on a US layout; `#` and `£` on a
/// UK one; AltGr's `@` and `€` on a German one; dead keys on US
/// International and French.
#[cfg(not(target_os = "macos"))]
fn layouts_on_x11() {
    for tool in ["xdotool", "setxkbmap"] {
        assert!(
            Command::new(tool).arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok(),
            "the X11 layout cases need {tool} (apt install xdotool x11-xkb-utils)"
        );
    }
    let app = Smoke::on_own_x11("layouts-x11");
    app.until_ready();
    let window = app.on_x("xdotool", &["search", "--sync", "--class", "yori"]);
    let window = window.lines().next().unwrap_or_default().to_string();
    app.on_x("xdotool", &["windowfocus", "--sync", &window]);
    app.until("the window has the keyboard", |s| s["window"]["focused"] == true);
    let typed = |layout: &[&str], keys: &[&str], want: &[u8]| {
        app.on_x("setxkbmap", layout);
        let got = app.bytes_read("", want.len(), || {
            let mut args = vec!["key", "--delay", "20"];
            args.extend_from_slice(keys);
            app.on_x("xdotool", &args);
        });
        assert_eq!(got, want, "{layout:?} {keys:?}: read {} not {}", hex(&got), hex(want));
    };
    // Ctrl+Shift+E has no app binding on Linux: the program's, its control byte.
    typed(&["-layout", "us"], &["ctrl+c", "alt+b", "ctrl+shift+e", "Escape", "ctrl+2"], b"\x03\x1bb\x05\x1b\x00");
    typed(&["-layout", "gb"], &["numbersign", "shift+3"], "#£".as_bytes());
    typed(&["-layout", "de"], &["ISO_Level3_Shift+q", "ISO_Level3_Shift+e", "z"], "@€z".as_bytes());
    // Ctrl with a non-ASCII letter: the letter as typed.
    typed(&["-layout", "de"], &["ctrl+adiaeresis", "ctrl+udiaeresis"], "äü".as_bytes());
    typed(
        &["-layout", "us", "-variant", "intl"],
        &["dead_acute", "e", "dead_diaeresis", "u", "dead_tilde", "n"],
        "éüñ".as_bytes(),
    );
    typed(&["-layout", "fr"], &["dead_circumflex", "e"], "ê".as_bytes());
}

#[cfg(target_os = "macos")]
fn layouts_on_x11() {}

/// The Wayland layouts, typed through a virtual keyboard whose keymap is
/// each real layout's, on the check's compositor of its own (no other
/// check's layout changes): the same cases as on X11.
#[cfg(not(target_os = "macos"))]
fn layouts_on_wayland() {
    use keyboard::code::*;
    use keyboard::{ALT, CONTROL, Keyboard, LEVEL3, SHIFT};
    let app = Smoke::new("layouts-wayland");
    let id = app.until_ready()["focus"].as_str().unwrap().to_string();
    let mut kb =
        Keyboard::new(&app.wayland_socket(), &app.root, "us").unwrap_or_else(|e| panic!("a virtual keyboard: {e}"));
    // The compositor gives the window the new keyboard: a key typed
    // reaches the shell once it has.
    let started = Instant::now();
    loop {
        kb.tap(&[], 0, E).unwrap();
        let s = app.state();
        if pane(&s, &id).is_some_and(|p| p["rows"].as_array().is_some_and(|r| r.iter().any(|r| r == "$ e"))) {
            break;
        }
        assert!(started.elapsed() < WAIT, "the virtual keyboard's keys never reached the window");
        std::thread::sleep(Duration::from_millis(200));
        app.key("ctrl-u");
    }
    app.key("ctrl-u");
    let root = app.root.clone();
    let mut typed = |layout: &str, taps: &[(&[u32], u32, u32)], want: &[u8]| {
        kb.set_layout(&root, layout).unwrap();
        let got = app.bytes_read("", want.len(), || {
            for &(holding, mods, code) in taps {
                kb.tap(holding, mods, code).unwrap();
            }
        });
        assert_eq!(got, want, "{layout}: read {} not {}", hex(&got), hex(want));
    };
    typed("us", &[(&[LEFT_CTRL], CONTROL, C), (&[LEFT_ALT], ALT, B), (&[], 0, ESC)], b"\x03\x1bb\x1b");
    typed("gb", &[(&[], 0, BACKSLASH), (&[LEFT_SHIFT], SHIFT, DIGIT_3)], "#£".as_bytes());
    typed("de", &[(&[RIGHT_ALT], LEVEL3, Q), (&[RIGHT_ALT], LEVEL3, E)], "@€".as_bytes());
    // Ctrl with a non-ASCII letter: the letter as typed.
    typed("de", &[(&[LEFT_CTRL], CONTROL, APOSTROPHE), (&[LEFT_CTRL], CONTROL, BRACKET_LEFT)], "äü".as_bytes());
    typed(
        "us(intl)",
        &[
            (&[], 0, APOSTROPHE),
            (&[], 0, E),
            (&[LEFT_SHIFT], SHIFT, APOSTROPHE),
            (&[], 0, U),
            (&[LEFT_SHIFT], SHIFT, GRAVE),
            (&[], 0, N),
        ],
        "éüñ".as_bytes(),
    );
    typed("fr", &[(&[], 0, BRACKET_LEFT), (&[], 0, E)], "ê".as_bytes());
}

#[cfg(target_os = "macos")]
fn layouts_on_wayland() {}

/// The colour of pixel `(x, y)`, in logical pixels, of a shot at `scale`.
fn pixel(shot: &(u32, u32, Vec<u8>), scale: f64, x: f64, y: f64) -> [u8; 3] {
    let (x, y) = ((x * scale) as usize, (y * scale) as usize);
    let i = (y * shot.0 as usize + x) * 4;
    [shot.2[i], shot.2[i + 1], shot.2[i + 2]]
}

/// Input methods: Japanese (romaji to kana to kanji, then commit),
/// Chinese pinyin (a candidate chosen), Korean (a syllable committed by
/// the next jamo) and Vietnamese Telex, each composed at the cursor,
/// underlined, and never sent until committed; committed text sent once;
/// Escape during a composition is the input method's, and only an Escape
/// it didn't use reaches the program; a watching pane (another person,
/// Kai, an editor of the session, handed control: D26) composes nothing,
/// and its commit goes nowhere.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn ime() {
    let mut app = Smoke::new("ime");
    let s = app.until_ready();
    let id = s["focus"].as_str().unwrap().to_string();
    let p = pane(&s, &id).unwrap().clone();
    let session = yori_client::SessionId::new(p["session"].as_str().unwrap());
    let (kai, here) = app.add_member_here("kai", &session, yori_client::Role::Editor);
    let mut at_kai = app.peers[kai].watch_on(&here, &TerminalId::new(p["terminal"].as_str().unwrap()), true);
    let app = app;
    let compose = |steps: &[&str]| {
        for step in steps {
            app.input(json!([{"type": "ime", "preedit": step}]));
            app.until(&format!("{step:?} being composed"), |s| pane(s, &id).is_some_and(|p| p["marked_text"] == *step));
        }
    };
    let commit = |text: &str| {
        app.input(json!([{"type": "ime", "commit": text}]));
        app.until("the composition done", |s| pane(s, &id).is_some_and(|p| p["marked_text"].is_null()));
    };
    let want = "日本你好한글ệ\x1b";
    let got = app.bytes_read("", want.len(), || {
        // Japanese: romaji to kana, then converted to kanji.
        let shot_path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ime-{}-before.png", std::process::id()));
        assert_eq!(app.ask(json!({"cmd": "shot", "path": shot_path}))["ok"], true);
        let plain = pixels(&shot_path);
        // After the shot, which brought the pane's frame (and its cursor) up to date.
        let before = app.state();
        compose(&["n", "に", "にh", "にほ", "にほn", "にほん", "日本"]);
        // Drawn at the cursor, underlined: the line under its cell.
        let shot_path2 = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ime-{}-during.png", std::process::id()));
        assert_eq!(app.ask(json!({"cmd": "shot", "path": shot_path2}))["ok"], true);
        let composing = pixels(&shot_path2);
        let p = pane(&before, &id).unwrap();
        let t = rect(&p["terminal_rect"]);
        let (cw, ch) = (before["cell"]["width"].as_f64().unwrap(), before["cell"]["height"].as_f64().unwrap());
        let scale = before["window"]["scale"].as_f64().unwrap_or(1.0);
        let at = &p["drawn"]["cursor"]["position"];
        let (col, row) = (at["col"].as_f64().unwrap(), at["row"].as_f64().unwrap());
        let (x, y) = (t.0 + (col + 0.5) * cw, t.1 + (row + 1.0) * ch - 1.5);
        assert_ne!(
            pixel(&plain, scale, x, y),
            pixel(&composing, scale, x, y),
            "the composition's underline at the cursor ({col}, {row}): {} and {}",
            shot_path.display(),
            shot_path2.display()
        );
        let _ = std::fs::remove_file(&shot_path);
        let _ = std::fs::remove_file(&shot_path2);
        commit("日本");
        // Chinese pinyin: a candidate chosen.
        compose(&["n", "ni", "nih", "niha", "nihao", "你好"]);
        commit("你好");
        // Korean: the next jamo commits the syllable before it.
        compose(&["ㅎ", "하", "한"]);
        app.input(json!([{"type": "ime", "commit": "한"}, {"type": "ime", "preedit": "ㄱ"}]));
        compose(&["ㄱ", "그", "글"]);
        commit("글");
        // Vietnamese Telex: e, ee is ê, then j adds the dot below.
        compose(&["e", "ê", "ệ"]);
        commit("ệ");
        // Escape cancels a composition: the input method's, not the program's.
        compose(&["に", "にほ"]);
        app.key("escape");
        app.input(json!([{"type": "ime", "preedit": ""}]));
        app.until("nothing composed", |s| pane(s, &id).is_some_and(|p| p["marked_text"].is_null()));
        // Watching, Kai driving: nothing is composed or sent,
        // and the pane says the commit went nowhere (D26).
        app.hand_over("kai");
        m6::hears(
            &app.peers[kai],
            &mut at_kai,
            "he drives",
            |e| matches!(e, yori_client::Event::Driver(Some(m)) if m.is_you),
        );
        app.until("watching", |s| pane(s, &id).is_some_and(|p| p["driving"] == false));
        app.input(json!([{"type": "ime", "preedit": "を"}, {"type": "ime", "commit": "を"}]));
        let s = app.until("the commit said to go nowhere", |s| {
            pane(s, &id).is_some_and(|p| p["announced"]["needs_you"] == true)
        });
        assert!(pane(&s, &id).unwrap()["marked_text"].is_null(), "a watching pane composed");
        // ⌘J takes it back (an owner takes).
        app.run("drive.take-or-hand-back");
        app.until("driving again", |s| pane(s, &id).is_some_and(|p| p["driving"] == true));
        // An Escape the input method didn't use.
        app.key("escape");
    });
    assert_eq!(String::from_utf8_lossy(&got), want, "read {}", hex(&got));

    // A composition left behind when the focus moves doesn't keep the
    // pane's keys: compose in A, split, commit in B, back to A, type.
    compose(&["に", "にほ"]);
    app.key("cmd-d");
    let s = app.until("the new pane at a prompt", |s| {
        focused(s).is_some_and(|p| p["id"] != id.as_str() && p["state"] == "running" && shows(p, "$"))
    });
    let b = focused(&s).unwrap()["id"].as_str().unwrap().to_string();
    app.until("A's composition dropped", |s| pane(s, &id).is_some_and(|p| p["marked_text"].is_null()));
    app.input(json!([{"type": "ime", "commit": "日本"}]));
    app.until("B has the commit", |s| pane(s, &b).is_some_and(|p| shows(p, "$ 日本")));
    app.key("cmd-[");
    app.until("A focused", |s| focused(s).is_some_and(|p| p["id"] == id.as_str()));
    let got = app.bytes_read("", 2, || app.type_text("ok"));
    assert_eq!(got, b"ok", "A's keys reach its program: read {}", hex(&got));
    drop(at_kai);
}

/// Another program owning the clipboard, for `big_paste` and the input
/// matrix: run by them as a process of its own on the check's display
/// (never anyone else's), it puts `YORI_SMOKE_CLIPBOARD`'s file on the
/// clipboard, says so, and serves it until its input closes. Nothing
/// unless a check runs it.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn clipboard_owner_helper() {
    // Or another program reading the clipboard: its text into the file.
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(out) = std::env::var_os("YORI_SMOKE_CLIPBOARD_READ").map(PathBuf::from) {
        let text = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            use wl_clipboard_rs::paste::{ClipboardType, MimeType, Seat, get_contents};
            match get_contents(ClipboardType::Regular, Seat::Unspecified, MimeType::Text) {
                Ok((mut pipe, _)) => {
                    let mut bytes = Vec::new();
                    let _ = std::io::Read::read_to_end(&mut pipe, &mut bytes);
                    bytes
                }
                Err(_) => Vec::new(),
            }
        } else {
            let c = x11_clipboard::Clipboard::new().expect("reaching the X server");
            let atoms = c.getter.atoms.clone();
            c.load(atoms.clipboard, atoms.utf8_string, atoms.property, Duration::from_secs(3)).unwrap_or_default()
        };
        std::fs::write(out, text).unwrap();
        return;
    }
    let Some(file) = std::env::var_os("YORI_SMOKE_CLIPBOARD").map(PathBuf::from) else { return };
    let text = std::fs::read(&file).unwrap();
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _x11; // the X11 owner lives until the end
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            use wl_clipboard_rs::copy::{MimeType, Options, Source};
            Options::new().copy(Source::Bytes(text.into_boxed_slice()), MimeType::Text).expect("owning the clipboard");
        } else {
            let c = x11_clipboard::Clipboard::new().expect("reaching the X server");
            let atoms = c.setter.atoms.clone();
            c.store(atoms.clipboard, atoms.utf8_string, text).expect("owning the clipboard");
            _x11 = c;
        }
        std::fs::write(file.with_extension("ready"), b"").unwrap();
        let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut Vec::new());
    }
    #[cfg(target_os = "macos")]
    let _ = text;
}

/// Another program owning the clipboard (`clipboard_owner_helper`) with
/// `text`, on `app`'s display, until the returned process is dropped.
#[cfg(all(unix, not(target_os = "macos")))]
fn clipboard_owner(app: &Smoke, text: &[u8]) -> Child {
    let file = app.root.join("clipboard.txt");
    let ready = file.with_extension("ready");
    let _ = std::fs::remove_file(&ready);
    std::fs::write(&file, text).unwrap();
    let mut owner = Command::new(std::env::current_exe().unwrap());
    owner
        .args(["--ignored", "--exact", "clipboard_owner_helper", "--nocapture"])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("YORI_SMOKE_CLIPBOARD", &file)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, v) in &app.env {
        if ["DISPLAY", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"].contains(&k.as_str()) {
            owner.env(k, v);
        }
    }
    let child = owner.spawn().expect("starting the clipboard's owner");
    wait_until(WAIT, "the clipboard's owner to take the clipboard", || if ready.exists() { Ok(()) } else { Err(()) });
    child
}

/// What another program reads from the macOS pasteboard now.
#[cfg(target_os = "macos")]
fn clipboard_text(_app: &Smoke) -> String {
    let out =
        Command::new("/usr/bin/pbpaste").stdin(Stdio::null()).stderr(Stdio::null()).output().expect("running pbpaste");
    assert!(out.status.success(), "pbpaste failed: {:?}", out.status);
    String::from_utf8(out.stdout).expect("pbpaste output was not UTF-8")
}

/// What another program reads from the clipboard of `app`'s display now.
#[cfg(all(unix, not(target_os = "macos")))]
fn clipboard_text(app: &Smoke) -> String {
    let out = app.root.join("clipboard-read.txt");
    let _ = std::fs::remove_file(&out);
    let mut reader = Command::new(std::env::current_exe().unwrap());
    reader
        .args(["--ignored", "--exact", "clipboard_owner_helper", "--nocapture"])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("YORI_SMOKE_CLIPBOARD_READ", &out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, v) in &app.env {
        if ["DISPLAY", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"].contains(&k.as_str()) {
            reader.env(k, v);
        }
    }
    let mut child = reader.spawn().expect("starting the clipboard's reader");
    let started = Instant::now();
    while child.try_wait().ok().flatten().is_none() {
        if started.elapsed() > WAIT {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the clipboard's reader didn't finish");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::fs::read_to_string(&out).unwrap_or_default()
}

/// A big paste (2 MB from another program's clipboard) reaches the
/// program whole, in order, inside one pair of brackets: the app sends
/// it in pieces no bigger than the daemon passes on.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn big_paste() {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // On X11 a display of its own: no other check's window owns its clipboard.
        let app = if std::env::var_os("YORI_SMOKE_WAYLAND").is_some() {
            Smoke::new("big-paste")
        } else {
            Smoke::on_own_x11("big-paste")
        };
        app.until_ready();
        let mut body = String::with_capacity(2_100_000);
        let mut i = 0;
        while body.len() < 2_000_000 {
            body.push_str(&format!("{i:07} the quick brown fox jumps over the lazy dog, é 日本\n"));
            i += 1;
        }
        let mut owner = clipboard_owner(&app, body.as_bytes());
        let want = [&b"\x1b[200~"[..], body.as_bytes(), b"\x1b[201~"].concat();
        let got = app.bytes_read("\\033[?2004h", want.len(), || app.key("cmd-v"));
        // Its input closed, the owner exits.
        drop(owner.stdin.take());
        let _ = owner.wait();
        if got != want {
            let at = got.iter().zip(&want).position(|(a, b)| a != b).unwrap_or(got.len().min(want.len()));
            panic!("read {} bytes of {}; first difference at byte {at}", got.len(), want.len());
        }
    }
}

/// The terminal basics: scrolling the pane's own view; selecting
/// by drag, word and line, and everything; copying as plain text; pasting
/// bracketed when the program asks; a program's clipboard write pasted
/// back, and none with the setting off; mouse reports in the program's
/// format, with Shift still selecting; focus reports; a bell's mark.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn basics() {
    let app = Smoke::new("basics");
    let id = app.until_ready()["focus"].as_str().unwrap().to_string();
    // Scrollback: the wheel scrolls the pane's own view; a key brings it back.
    app.type_text("seq 1 80; printf 'alpha beta gamma\\n'\n");
    let s = app.until("the lines", |s| pane(s, &id).is_some_and(|p| drew_line(p, "alpha beta gamma")));
    let p = pane(&s, &id).unwrap().clone();
    let t = rect(&p["terminal_rect"]);
    let (cw, ch) = (s["cell"]["width"].as_f64().unwrap(), s["cell"]["height"].as_f64().unwrap());
    let at = |col: f64, row: f64| (t.0 + (col + 0.5) * cw, t.1 + (row + 0.5) * ch);
    let (x, y) = at(10.0, 5.0);
    app.input(json!([{"type": "scroll", "x": x, "y": y, "rows": -20}]));
    app.until("scrolled up", |s| pane(s, &id).is_some_and(|p| p["scroll"]["at_bottom"] == false));
    app.type_text(" ");
    let s = app.until("back down", |s| pane(s, &id).is_some_and(|p| p["scroll"]["at_bottom"] == true));
    app.key("backspace");

    // Selecting: a word, a line, a drag, a click (nothing), everything.
    let row_of = |text: &str| {
        let s = app.state();
        screen_rows(pane(&s, &id).unwrap()).iter().position(|r| r == text).unwrap_or_else(|| panic!("no row {text:?}"))
            as f64
    };
    let row = row_of("alpha beta gamma");
    let _ = &s;
    let selection = |s: &Value| pane(s, &id).map(|p| p["selection"].clone()).unwrap_or(Value::Null);
    let (x, y) = at(7.0, row);
    app.input(json!([{"type": "pointer", "action": "double-click", "x": x, "y": y}]));
    app.until("the word selected", |s| selection(s) == "beta");
    // On another cell: a click on the same one soon after would be the
    // double-click's third.
    let (x2, _) = at(2.0, row);
    app.input(json!([{"type": "pointer", "action": "triple-click", "x": x2, "y": y}]));
    app.until("the line selected", |s| selection(s) == "alpha beta gamma");
    let (x0, _) = at(0.0, row);
    let (x1, _) = at(9.0, row);
    app.input(json!([
        {"type": "pointer", "action": "down", "x": x0, "y": y},
        {"type": "pointer", "action": "move", "x": x1, "y": y},
        {"type": "pointer", "action": "up", "x": x1, "y": y},
    ]));
    app.until("the drag selected", |s| selection(s) == "alpha beta");
    app.input(json!([{"type": "pointer", "action": "click", "x": x1, "y": y}]));
    app.until("a click selects nothing", |s| selection(s).is_null());
    app.key("cmd-a");
    app.until("everything selected", |s| {
        selection(s).as_str().is_some_and(|t| t.contains("\n1\n2\n3\n") && t.contains("\n80\nalpha beta gamma"))
    });

    // Copy a word, then paste it into a program that asked for brackets.
    app.input(json!([{"type": "pointer", "action": "double-click", "x": x, "y": y}]));
    app.until("the word selected", |s| selection(s) == "beta");
    app.key("cmd-c");
    let got = app.bytes_read("\\033[?2004h", 16, || app.key("cmd-v"));
    assert_eq!(got, b"\x1b[200~beta\x1b[201~", "read {}", hex(&got));
    // Without brackets, a pasted line break is a carriage return.
    let row = row_of("alpha beta gamma");
    let ((xa, ya), (xb, yb)) = (at(0.0, row - 1.0), at(4.0, row));
    app.input(json!([
        {"type": "pointer", "action": "down", "x": xa, "y": ya},
        {"type": "pointer", "action": "move", "x": xb, "y": yb},
        {"type": "pointer", "action": "up", "x": xb, "y": yb},
    ]));
    app.until("two lines selected", |s| selection(s) == "80\nalpha");
    app.key("cmd-c");
    let got = app.bytes_read("", 8, || app.key("cmd-v"));
    assert_eq!(got, b"80\ralpha", "read {}", hex(&got));

    // A program writes the clipboard (OSC 52): it's pasted back.
    app.type_text("printf '\\033]52;c;ZnJvbS1wcm9ncmFt\\a'; echo wrote\n");
    app.until("the write", |s| pane(s, &id).is_some_and(|p| shows_line(p, "wrote")));
    let got = app.bytes_read("\\033[?2004h", 24, || app.key("cmd-v"));
    assert_eq!(got, b"\x1b[200~from-program\x1b[201~", "read {}", hex(&got));

    // Mouse reports, SGR format: a click and the wheel; Shift+click
    // selects instead and reports nothing, and so does a right click,
    // which opens the pane menu whatever the program asked. The middle button's
    // report comes last, so the right click, between, is known to have reported
    // nothing.
    let s = app.state();
    let p = pane(&s, &id).unwrap();
    let t = rect(&p["terminal_rect"]);
    let (x, y) = (t.0 + 5.5 * cw, t.1 + 3.5 * ch);
    let want: &[u8] = b"\x1b[<0;6;4M\x1b[<0;6;4m\x1b[<64;6;4M\x1b[<1;6;4M\x1b[<1;6;4m";
    let got = app.bytes_read("\\033[?1000h\\033[?1006h", want.len(), || {
        app.until("the program has the mouse", |s| pane(s, &id).is_some_and(|p| p["mouse_tracking"] == true));
        app.input(json!([
            {"type": "pointer", "action": "click", "x": x, "y": y},
            {"type": "pointer", "action": "click", "x": x, "y": y, "mods": ["shift"]},
            {"type": "scroll", "x": x, "y": y, "rows": -1},
            {"type": "pointer", "action": "click", "x": x, "y": y, "button": "right"},
        ]));
        app.until("the pane menu", |s| s["pane_menu"]["pane"].as_str() == Some(id.as_str()));
        app.key("escape");
        app.until("the pane menu gone", |s| s["pane_menu"].is_null());
        app.input(json!([{"type": "pointer", "action": "click", "x": x, "y": y, "button": "middle"}]));
    });
    assert_eq!(got, want, "read {}", hex(&got));

    // Focus reports, when the program asks (mode 1004).
    let got = app.bytes_read("\\033[?1004h", 6, || {
        app.input(json!([{"type": "focus", "focused": true}]));
        app.until("focused", |s| s["window"]["focused"] == true);
        app.input(json!([{"type": "focus", "focused": false}]));
    });
    assert_eq!(got, b"\x1b[I\x1b[O", "read {}", hex(&got));

    // A bell: a brief mark on the pane bar, then gone.
    app.type_text("printf '\\a'\n");
    app.until("the bell's mark", |s| pane(s, &id).is_some_and(|p| p["bell_shown"] == true));
    app.until("the mark gone", |s| pane(s, &id).is_some_and(|p| p["bell_shown"] == false));
    drop(app);

    // With clipboard writes off, a program's write doesn't reach it: what
    // was copied before is what's pasted.
    let app = Smoke::with_settings("basics-no-writes", Some("clipboard_writes = false\n"), (960.0, 640.0), &[]);
    let id = app.until_ready()["focus"].as_str().unwrap().to_string();
    app.type_text("echo kept; printf '\\033]52;c;ZnJvbS1wcm9ncmFt\\a'; echo wrote\n");
    let s = app.until("the write", |s| pane(s, &id).is_some_and(|p| shows_line(p, "wrote")));
    let p = pane(&s, &id).unwrap();
    let t = rect(&p["terminal_rect"]);
    let row = screen_rows(p).iter().position(|r| r == "kept").unwrap() as f64;
    let (x, y) = (t.0 + 1.5 * cw, t.1 + (row + 0.5) * ch);
    app.input(json!([{"type": "pointer", "action": "double-click", "x": x, "y": y}]));
    app.until("the word selected", |s| pane(s, &id).is_some_and(|p| p["selection"] == "kept"));
    app.key("cmd-c");
    let got = app.bytes_read("\\033[?2004h", 16, || app.key("cmd-v"));
    assert_eq!(got, b"\x1b[200~kept\x1b[201~", "read {}", hex(&got));
}

// ---- the Linux half of the manual input matrix ----

/// Real input into the app on the check's own display: on X11 its own X
/// server's keys, layouts and pointer (`xdotool`, `setxkbmap`); on
/// Wayland a virtual keyboard and pointer on its compositor of its own.
#[cfg(all(unix, not(target_os = "macos")))]
enum Typist {
    X11 { window: String, display: String },
    Wayland { keyboard: Box<keyboard::Keyboard>, pointer: Box<pointer::Pointer>, origin: (f64, f64), sway: PathBuf },
}

/// One key on Wayland: the modifier keys held, their masks, the key.
#[cfg(all(unix, not(target_os = "macos")))]
type Tap = (&'static [u32], u32, u32);

#[cfg(all(unix, not(target_os = "macos")))]
impl Typist {
    /// Real input for `app`, its window given the keyboard.
    fn new(app: &Smoke) -> Typist {
        if std::env::var_os("YORI_SMOKE_WAYLAND").is_none() {
            let window = app.on_x("xdotool", &["search", "--sync", "--class", "yori"]);
            let window = window.lines().next().unwrap_or_default().to_string();
            app.on_x("xdotool", &["windowfocus", "--sync", &window]);
            app.until("the window has the keyboard", |s| s["window"]["focused"] == true);
            // Wholly on the screen: past its edge the real pointer stops
            // at the edge, and a click lands somewhere else.
            let pairs = |out: String| -> Vec<(String, i64)> {
                out.lines()
                    .filter_map(|l| l.split_once('=').and_then(|(k, v)| Some((k.to_string(), v.trim().parse().ok()?))))
                    .collect()
            };
            let value = |kv: &[(String, i64)], k: &str| kv.iter().find(|(n, _)| n == k).map(|(_, v)| *v).unwrap();
            let at = pairs(app.on_x("xdotool", &["getwindowgeometry", "--shell", &window]));
            let screen = app.on_x("xdotool", &["getdisplaygeometry"]);
            let screen: Vec<i64> = screen.split_whitespace().filter_map(|n| n.parse().ok()).collect();
            let (x, y, w, h) = (value(&at, "X"), value(&at, "Y"), value(&at, "WIDTH"), value(&at, "HEIGHT"));
            assert!(
                x >= 0 && y >= 0 && x + w <= screen[0] && y + h <= screen[1],
                "the window ({w} × {h} at {x}, {y}) isn't wholly on its X screen ({screen:?})"
            );
            let display = app.own_x.as_ref().expect("its own X server").1.clone();
            return Typist::X11 { window, display };
        }
        let sway = app.sway_ipc();
        let tree: Value =
            serde_json::from_str(&run_tool("swaymsg", &["-s", &sway.display().to_string(), "-t", "get_tree"]))
                .expect("the compositor's tree");
        fn find(node: &Value) -> Option<&Value> {
            if node["app_id"] == "yori" {
                return Some(node);
            }
            ["nodes", "floating_nodes"].iter().flat_map(|k| node[k].as_array().into_iter().flatten()).find_map(find)
        }
        let rect = &find(&tree).expect("the app's window in the compositor's tree")["rect"];
        let origin = (rect["x"].as_f64().unwrap(), rect["y"].as_f64().unwrap());
        let socket = app.wayland_socket();
        let keyboard = Box::new(keyboard::Keyboard::new(&socket, &app.root, "us").expect("a virtual keyboard"));
        let pointer = Box::new(pointer::Pointer::new(&socket, (1920, 1280)).expect("a virtual pointer"));
        let mut typist = Typist::Wayland { keyboard, pointer, origin, sway };
        // Into the window once: the press that comes with the pointer's
        // first entering a window is lost, so no click is the first.
        if let Typist::Wayland { pointer, .. } = &mut typist {
            pointer.move_to(origin.0 + 300.0, origin.1 + 300.0).unwrap();
            pointer.move_to(origin.0 + 301.0, origin.1 + 300.0).unwrap();
        }
        // The window has the new keyboard once a key typed reaches the shell.
        let id = app.state()["focus"].as_str().unwrap().to_string();
        let started = Instant::now();
        loop {
            typist.keys(&[], &[(&[], 0, keyboard::code::E)]);
            if pane(&app.state(), &id).is_some_and(|p| screen_rows(p).iter().any(|r| r == "$ e")) {
                break;
            }
            assert!(started.elapsed() < WAIT, "the virtual keyboard's keys never reached the window");
            std::thread::sleep(Duration::from_millis(200));
            app.key("ctrl-u");
        }
        app.key("ctrl-u");
        typist
    }

    /// Switch layout: an xkeyboard-config name (`us`, `gb`, `de`, `fr`,
    /// `us(intl)`).
    fn layout(&mut self, app: &Smoke, name: &str) {
        match self {
            Typist::X11 { .. } => {
                let args: Vec<&str> = match name.split_once('(') {
                    Some((layout, variant)) => vec!["-layout", layout, "-variant", variant.trim_end_matches(')')],
                    None => vec!["-layout", name],
                };
                app.on_x("setxkbmap", &args);
            }
            Typist::Wayland { keyboard, .. } => keyboard.set_layout(&app.root, name).unwrap(),
        }
    }

    /// Type: on X11 `x11`'s keys (xdotool's names), on Wayland `wayland`'s.
    fn keys(&mut self, x11: &[&str], wayland: &[Tap]) {
        match self {
            Typist::X11 { display, .. } => {
                let mut args = vec!["key", "--delay", "20"];
                args.extend_from_slice(x11);
                run_tool_on(display, "xdotool", &args);
            }
            Typist::Wayland { keyboard, .. } => {
                for &(holding, mods, code) in wayland {
                    keyboard.tap(holding, mods, code).unwrap();
                }
            }
        }
    }

    /// Click `times` at window point `(x, y)`, Shift held if `shift`.
    fn click(&mut self, x: f64, y: f64, times: u32, shift: bool) {
        match self {
            Typist::X11 { window, display } => {
                let display = display.clone();
                let (xs, ys, n) = (format!("{}", x as i64), format!("{}", y as i64), times.to_string());
                run_tool_on(&display, "xdotool", &["mousemove", "--window", window, &xs, &ys]);
                if shift {
                    run_tool_on(&display, "xdotool", &["keydown", "shift"]);
                }
                run_tool_on(&display, "xdotool", &["click", "--repeat", &n, "--delay", "40", "1"]);
                if shift {
                    run_tool_on(&display, "xdotool", &["keyup", "shift"]);
                }
            }
            Typist::Wayland { keyboard, pointer, origin, .. } => {
                if shift {
                    keyboard.hold(keyboard::code::LEFT_SHIFT, keyboard::SHIFT, true).unwrap();
                }
                pointer.click(origin.0 + x, origin.1 + y, pointer::LEFT, times).unwrap();
                if shift {
                    keyboard.hold(keyboard::code::LEFT_SHIFT, keyboard::SHIFT, false).unwrap();
                }
            }
        }
    }

    /// Drag from window point `from` to `to` with the left button.
    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        match self {
            Typist::X11 { window, display } => {
                let display = display.clone();
                let p = |v: f64| format!("{}", v as i64);
                run_tool_on(&display, "xdotool", &["mousemove", "--window", window, &p(from.0), &p(from.1)]);
                run_tool_on(&display, "xdotool", &["mousedown", "1"]);
                run_tool_on(&display, "xdotool", &["mousemove", "--window", window, &p(to.0), &p(to.1)]);
                run_tool_on(&display, "xdotool", &["mouseup", "1"]);
            }
            Typist::Wayland { pointer, origin, .. } => {
                pointer.move_to(origin.0 + from.0, origin.1 + from.1).unwrap();
                pointer.button(pointer::LEFT, true).unwrap();
                pointer.move_to(origin.0 + to.0, origin.1 + to.1).unwrap();
                pointer.button(pointer::LEFT, false).unwrap();
            }
        }
    }

    /// Return real keyboard focus to the app's main window after closing a secondary window.
    fn focus_main(&self, app: &Smoke) {
        if let Typist::X11 { window, display } = self {
            run_tool_on(display, "xdotool", &["windowfocus", "--sync", window]);
        }
        app.until("the main window has the keyboard", |s| s["window"]["focused"] == true);
    }

    /// Focus a secondary window opened by the app (such as the dedicated
    /// handover review window) and wait until the app reports it focused.
    fn focus_named_window(&self, app: &Smoke, title: &str, focused: impl Fn(&Value) -> bool) -> Option<String> {
        match self {
            Typist::X11 { window: main, display } => {
                let pattern = format!("^{title}$");
                let out = run_tool_on(display, "xdotool", &["search", "--sync", "--name", &pattern]);
                let target = out
                    .lines()
                    .find(|line| !line.is_empty() && *line != main.as_str())
                    .unwrap_or_else(|| panic!("no X11 window titled {title:?} besides main {main}"))
                    .to_string();
                run_tool_on(display, "xdotool", &["windowfocus", "--sync", &target]);
                app.until("the named window has the keyboard", focused);
                Some(target)
            }
            Typist::Wayland { .. } => {
                app.until("the named window has the keyboard", focused);
                None
            }
        }
    }

    /// Give the keyboard to another window, then back to the app's: on
    /// X11 a clock's window on the check's X server; on Wayland another
    /// workspace of the compositor and back.
    fn away_and_back(&mut self, app: &Smoke) {
        self.away_and_back_for(app, None, |s| s["window"]["focused"] == true);
    }

    /// Like `away_and_back`, returning focus to `x11_window` (when given)
    /// and checking `focused` to confirm focus left and returned.
    fn away_and_back_for(&mut self, app: &Smoke, x11_window: Option<&str>, focused: impl Fn(&Value) -> bool) {
        match self {
            Typist::X11 { window, display } => {
                let target = x11_window.unwrap_or(window).to_string();
                let display = display.clone();
                let mut clock = Command::new("xclock")
                    .args(["-geometry", "80x80+1100+0"])
                    .env_clear()
                    .env("DISPLAY", &display)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .expect("xclock (apt install x11-apps)");
                let other = run_tool_on(&display, "xdotool", &["search", "--sync", "--class", "xclock"]);
                let other = other.lines().next().unwrap_or_default().to_string();
                run_tool_on(&display, "xdotool", &["windowfocus", "--sync", &other]);
                app.until("the window lost the keyboard", |s| !focused(s));
                run_tool_on(&display, "xdotool", &["windowfocus", "--sync", &target]);
                app.until("the window has the keyboard again", focused);
                let _ = clock.kill();
                let _ = clock.wait();
            }
            Typist::Wayland { sway, .. } => {
                let sock = sway.display().to_string();
                run_tool("swaymsg", &["-s", &sock, "workspace", "9"]);
                app.until("the window lost the keyboard", |s| !focused(s));
                run_tool("swaymsg", &["-s", &sock, "workspace", "1"]);
                app.until("the window has the keyboard again", focused);
            }
        }
    }
}

/// Alternate scroll (mode 1007): on the alternate
/// screen the wheel sends cursor keys, in the program's cursor-key mode,
/// at most 10 a scroll; Shift+wheel sends nothing; a program that turned
/// the mode off gets nothing. Then `less`, as a person uses it: the wheel
/// scrolls it, and once another person drives (Kai, an editor of the
/// session, handed control: D26), this pane only watches and its wheel
/// sends nothing.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn alternate_scroll() {
    let mut app = Smoke::new("alternate-scroll");
    let id = app.until_ready()["focus"].as_str().unwrap().to_string();
    let s = app.state();
    let r = rect(&pane(&s, &id).unwrap()["rect"]);
    let (x, y) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    let wheel = |rows: i64| json!({"type": "scroll", "x": x, "y": y, "rows": rows});
    let shift_wheel = |rows: i64| json!({"type": "scroll", "x": x, "y": y, "rows": rows, "mods": ["shift"]});
    let leave = "\\033[?1007h\\033[?1049l";

    let want = b"\x1b[B\x1b[B\x1b[B\x1b[A\x1b[Ax";
    let got = app.bytes_read_then("\\033[?1049h", leave, want.len(), || {
        app.input(json!([wheel(3), wheel(-2), shift_wheel(5), key("x")]));
    });
    assert_eq!(hex(&got), hex(want), "the wheel as cursor keys, Shift+wheel nothing");
    // However far one turn goes, at most 10 keys (a display refresh's).
    let mut want = b"\x1b[B".repeat(10);
    want.push(b'x');
    let got = app.bytes_read_then("\\033[?1049h", leave, want.len(), || {
        app.input(json!([wheel(500), key("x")]));
    });
    assert_eq!(hex(&got), hex(&want), "at most 10");

    let want = b"\x1bOB\x1bOAx";
    let got = app.bytes_read_then("\\033[?1049h\\033[?1h", leave, want.len(), || {
        app.input(json!([wheel(1), wheel(-1), key("x")]));
    });
    assert_eq!(hex(&got), hex(want), "application cursor keys");

    let got = app.bytes_read_then("\\033[?1049h\\033[?1007l", leave, 1, || {
        app.input(json!([wheel(3), wheel(-3), key("x")]));
    });
    assert_eq!(hex(&got), hex(b"x"), "alternate scroll turned off: the wheel sends nothing");

    // A pager, as a person uses it.
    let top = |s: &Value| pane(s, &id).and_then(|p| screen_rows(p).first().cloned()).unwrap_or_default();
    app.type_text("seq 1 300 | less\n");
    app.until("less showing the first line", |s| {
        pane(s, &id).is_some_and(|p| p["alternate_screen"] == true) && top(s) == "1"
    });
    app.input(json!([wheel(3)]));
    app.until("less scrolled down 3", |s| top(s) == "4");
    app.input(json!([shift_wheel(3), wheel(-1)]));
    app.until("less scrolled up 1, Shift+wheel having sent nothing", |s| top(s) == "3");

    // Another person drives: this pane watches, and its wheel sends nothing.
    let p = pane(&app.state(), &id).unwrap().clone();
    let terminal = TerminalId::new(p["terminal"].as_str().unwrap());
    let session = yori_client::SessionId::new(p["session"].as_str().unwrap());
    let size = Size::new(p["size"]["cols"].as_u64().unwrap() as u16, p["size"]["rows"].as_u64().unwrap() as u16);
    let (kai, here) = app.add_member_here("kai", &session, yori_client::Role::Editor);
    let mut attachment = app.peers[kai].watch_on_at(&here, &terminal, size, true);
    app.hand_over("kai");
    m6::hears(
        &app.peers[kai],
        &mut attachment,
        "he drives",
        |e| matches!(e, yori_client::Event::Driver(Some(m)) if m.is_you),
    );
    app.until("the pane to watch", |s| pane(s, &id).is_some_and(|p| p["driving"] == false));
    app.input(json!([wheel(3)]));
    // The driver's own key after it: one line down from where it was.
    attachment.input(&b"\x1bOB"[..]).expect("a key from the driver");
    app.until("less moved only by the driver's key", |s| top(s) == "4");
    attachment.input(&b"q"[..]).expect("quit less");
    app.until("back on the shell", |s| pane(s, &id).is_some_and(|p| p["alternate_screen"] == false));
    drop(attachment);
}

/// Run `tool` with `args`, with no display; its output. It must succeed.
#[cfg(all(unix, not(target_os = "macos")))]
fn run_tool(tool: &str, args: &[&str]) -> String {
    let out = Command::new(tool).args(args).stdin(Stdio::null()).output().unwrap_or_else(|e| panic!("{tool}: {e}"));
    assert!(out.status.success(), "{tool} {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// Run `tool` on X display `display` (a check's own); its output.
#[cfg(all(unix, not(target_os = "macos")))]
fn run_tool_on(display: &str, tool: &str, args: &[&str]) -> String {
    let out = Command::new(tool)
        .args(args)
        .env_clear()
        .env("DISPLAY", display)
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|e| panic!("{tool}: {e}"));
    assert!(out.status.success(), "{tool} {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// The results of the matrix's cases on one backend.
#[cfg(all(unix, not(target_os = "macos")))]
struct Matrix {
    backend: &'static str,
    rows: Vec<(u32, String)>,
    /// The last case failed: the next starts in a fresh tab.
    broken: bool,
}

#[cfg(all(unix, not(target_os = "macos")))]
impl Matrix {
    fn say(&mut self, case: u32, result: String) {
        println!("{}", json!({"matrix": case, "backend": self.backend, "result": result}));
        self.rows.push((case, result));
    }

    /// Run case `case` against `app`: "pass", or "fail: why" (a panic
    /// included), and carry on.
    fn run(&mut self, app: &Smoke, case: u32, f: impl FnOnce()) {
        self.fresh(app);
        let result = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
            Ok(()) => "pass".to_string(),
            Err(e) => {
                self.broken = true;
                let why = e
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                format!("fail: {}", why.lines().next().unwrap_or(""))
            }
        };
        self.say(case, result);
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
impl Matrix {
    /// After a failed case, a new tab: a program may still be reading in
    /// the old one.
    fn fresh(&mut self, app: &Smoke) {
        if self.broken {
            let _ = app.try_run("pane.close", &[]);
            let _ = app.try_run("session.new", &[]);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.until_ready()));
            self.broken = false;
        }
    }
}

/// The window point of cell `(col, row)` of the focused pane.
fn cell_point(app: &Smoke, col: f64, row: f64) -> (f64, f64) {
    let s = app.state();
    let p = focused(&s).unwrap();
    let t = rect(&p["terminal_rect"]);
    let (cw, ch) = (s["cell"]["width"].as_f64().unwrap(), s["cell"]["height"].as_f64().unwrap());
    (t.0 + (col + 0.5) * cw, t.1 + (row + 0.5) * ch)
}

/// The Linux half of the manual input matrix (engineering/input-matrix.md),
/// with real input on the check's own display: every case it can drive,
/// pass or fail, printed as JSON lines and written to
/// `target/tmp/input-matrix-<backend>.json`. Runs only with
/// `YORI_SMOKE_MATRIX=1` (`YORI_SMOKE_MATRIX=1 just app-smoke x11 1
/// input_matrix`); it fails if a case it ran failed.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn input_matrix() {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if std::env::var_os("YORI_SMOKE_MATRIX").is_none() {
            return;
        }
        use keyboard::code::*;
        use keyboard::{ALT, CONTROL, LEVEL3, SHIFT};
        let wayland = std::env::var_os("YORI_SMOKE_WAYLAND").is_some();
        let mut m = Matrix { backend: if wayland { "wayland" } else { "x11" }, rows: Vec::new(), broken: false };
        // `YORI_SMOKE_MATRIX=ime`: the input-method cases only.
        let everything = std::env::var_os("YORI_SMOKE_MATRIX").is_some_and(|v| v != "ime");
        if everything {
            let app = Smoke::for_matrix("matrix", None, false);
            app.until_ready();
            let t = std::cell::RefCell::new(Typist::new(&app));
            let typed = |layout: &str, x11: &[&str], way: &[Tap], want: &[u8]| {
                t.borrow_mut().layout(&app, layout);
                let got = app.bytes_read("", want.len(), || t.borrow_mut().keys(x11, way));
                assert_eq!(got, want, "read {} not {}", hex(&got), hex(want));
            };
            let ctrl: &'static [u32] = &[LEFT_CTRL];
            m.run(&app, 1, || {
                typed(
                    "us",
                    &["ctrl+c", "ctrl+d", "ctrl+z"],
                    &[(ctrl, CONTROL, C), (ctrl, CONTROL, D), (ctrl, CONTROL, Z)],
                    b"\x03\x04\x1a",
                )
            });
            m.run(&app, 2, || {
                typed(
                    "us",
                    &["ctrl+2", "ctrl+3", "ctrl+8"],
                    &[(ctrl, CONTROL, DIGIT_2), (ctrl, CONTROL, DIGIT_3), (ctrl, CONTROL, DIGIT_8)],
                    b"\x00\x1b\x7f",
                )
            });
            m.run(&app, 3, || {
                typed(
                    "us",
                    &["ctrl+bracketleft", "ctrl+i", "ctrl+m", "ctrl+Return"],
                    &[(ctrl, CONTROL, BRACKET_LEFT), (ctrl, CONTROL, I), (ctrl, CONTROL, M), (ctrl, CONTROL, ENTER)],
                    b"\x1b\t\r\r",
                )
            });
            let ctrl_shift: &'static [u32] = &[LEFT_CTRL, LEFT_SHIFT];
            m.run(&app, 4, || {
                // Ctrl+Shift+A is bound (select all): nothing; Ctrl+Shift+E isn't: ^E.
                typed(
                    "us",
                    &["ctrl+shift+a", "ctrl+shift+e"],
                    &[(ctrl_shift, CONTROL | SHIFT, A), (ctrl_shift, CONTROL | SHIFT, E)],
                    b"\x05",
                )
            });
            let alt: &'static [u32] = &[LEFT_ALT];
            m.run(&app, 5, || typed("us", &["alt+b", "alt+f"], &[(alt, ALT, B), (alt, ALT, F)], b"\x1bb\x1bf"));
            for case in [6, 7, 8] {
                m.say(case, "n/a: Option-as-Alt is the Mac's (on Linux Alt is always Alt, case 5)".into());
            }
            let shift: &'static [u32] = &[LEFT_SHIFT];
            m.run(&app, 9, || {
                typed(
                    "gb",
                    &["numbersign", "shift+3"],
                    &[(&[], 0, BACKSLASH), (shift, SHIFT, DIGIT_3)],
                    "#£".as_bytes(),
                )
            });
            let altgr: &'static [u32] = &[RIGHT_ALT];
            m.run(&app, 10, || {
                typed(
                    "de",
                    &["ISO_Level3_Shift+q", "ISO_Level3_Shift+e"],
                    &[(altgr, LEVEL3, Q), (altgr, LEVEL3, E)],
                    "@€".as_bytes(),
                )
            });
            m.run(&app, 11, || {
                typed(
                    "us(intl)",
                    &["dead_acute", "e", "dead_diaeresis", "u", "dead_tilde", "n"],
                    &[
                        (&[], 0, APOSTROPHE),
                        (&[], 0, E),
                        (shift, SHIFT, APOSTROPHE),
                        (&[], 0, U),
                        (shift, SHIFT, GRAVE),
                        (&[], 0, N),
                    ],
                    "éüñ".as_bytes(),
                )
            });
            m.run(&app, 12, || {
                typed("fr", &["dead_circumflex", "e"], &[(&[], 0, BRACKET_LEFT), (&[], 0, E)], "ê".as_bytes())
            });
            t.borrow_mut().layout(&app, "us");
            for (case, engine) in [
                (14, "Chinese pinyin (fcitx5-chinese-addons)"),
                (15, "Korean (fcitx5-hangul)"),
                (16, "Vietnamese (fcitx5-unikey)"),
            ] {
                m.say(case, format!("not run: no {engine} engine is installed on the dev server"));
            }

            // 19: select with the real pointer, copy, and another program reads it.
            m.run(&app, 19, || {
                app.type_text("printf 'alpha beta gamma\\n'\n");
                let row_of = || {
                    let s = app.state();
                    screen_rows(focused(&s).unwrap()).iter().rposition(|r| r == "alpha beta gamma").unwrap() as f64
                };
                // The prompt after it too: the screen may scroll once more
                // when it comes, moving the line.
                app.until("the line, then the prompt", |s| {
                    focused(s).is_some_and(|p| {
                        let rows = screen_rows(p);
                        rows.iter()
                            .rposition(|r| r == "alpha beta gamma")
                            .is_some_and(|at| rows.get(at + 1).is_some_and(|r| r.starts_with('$')))
                    })
                });
                app.until("the view on the live screen", |s| {
                    focused(s).is_some_and(|p| p["scroll"]["at_bottom"] == true)
                });
                let row = row_of();
                let selection = |s: &Value| focused(s).map(|p| p["selection"].clone()).unwrap_or(Value::Null);
                let (x, y) = cell_point(&app, 7.0, row);
                t.borrow_mut().click(x, y, 2, false);
                let what = format!("the word selected (a double click at {x:.0}, {y:.0}: row {row}, column 7)");
                let s = app.until_within(WAIT, &what, |s| selection(s) == "beta" || selection(s).is_string());
                assert_eq!(selection(&s), "beta", "{what}; scroll {}", focused(&s).unwrap()["scroll"]);
                t.borrow_mut().keys(&["ctrl+shift+c"], &[(ctrl_shift, CONTROL | SHIFT, C)]);
                app.until("another program reads it", |_| clipboard_text(&app) == "beta");
                let (x2, _) = cell_point(&app, 2.0, row);
                t.borrow_mut().click(x2, y, 3, false);
                app.until("the line selected", |s| selection(s) == "alpha beta gamma");
                t.borrow_mut().drag(cell_point(&app, 0.0, row), cell_point(&app, 9.0, row));
                app.until("the drag selected", |s| selection(s) == "alpha beta");
                t.borrow_mut().keys(&["ctrl+shift+c"], &[(ctrl_shift, CONTROL | SHIFT, C)]);
                app.until("another program reads the drag", |_| clipboard_text(&app) == "alpha beta");
                t.borrow_mut().keys(&["ctrl+shift+a"], &[(ctrl_shift, CONTROL | SHIFT, A)]);
                app.until("everything selected", |s| {
                    selection(s).as_str().is_some_and(|t| t.contains("alpha beta gamma\n"))
                });
            });
            // 20: another program's clipboard pasted, bracketed.
            m.run(&app, 20, || {
                let mut owner = clipboard_owner(&app, b"a\nb");
                let want = b"\x1b[200~a\nb\x1b[201~";
                let got = app.bytes_read("\\033[?2004h", want.len(), || {
                    t.borrow_mut().keys(&["ctrl+shift+v"], &[(ctrl_shift, CONTROL | SHIFT, keyboard::code::V)])
                });
                drop(owner.stdin.take());
                let _ = owner.wait();
                assert_eq!(got, want, "read {}", hex(&got));
            });
            // 21: a program's clipboard write reaches another program.
            m.run(&app, 21, || {
                app.type_text("printf '\\033]52;c;aGk=\\a'; echo wrote-21\n");
                app.until("the write", |s| focused(s).is_some_and(|p| shows_line(p, "wrote-21")));
                app.until("another program reads it", |_| clipboard_text(&app) == "hi");
            });
            // 22: mouse reports from the real pointer; Shift+click selects instead.
            m.run(&app, 22, || {
                let want = b"\x1b[<0;6;4M\x1b[<0;6;4m";
                let got = app.bytes_read("\\033[?1000h\\033[?1006h", want.len(), || {
                    app.until("the program has the mouse", |s| focused(s).is_some_and(|p| p["mouse_tracking"] == true));
                    let (x, y) = cell_point(&app, 5.0, 3.0);
                    t.borrow_mut().click(x, y, 1, true);
                    t.borrow_mut().click(x, y, 1, false);
                });
                assert_eq!(got, want, "read {}", hex(&got));
            });
            // 23: focus reports as the keyboard leaves the window and comes back.
            m.run(&app, 23, || {
                let got = app.bytes_read("\\033[?1004h", 6, || t.borrow_mut().away_and_back(&app));
                assert_eq!(got, b"\x1b[O\x1b[I", "read {}", hex(&got));
            });
            // 24: the bell's mark.
            m.run(&app, 24, || {
                app.type_text("printf '\\a'\n");
                app.until("the bell's mark", |s| focused(s).is_some_and(|p| p["bell_shown"] == true));
                app.until("the mark gone", |s| focused(s).is_some_and(|p| p["bell_shown"] == false));
            });
            drop(t);
            drop(app);

            // 21, with `clipboard_writes = false`: the clipboard is unchanged.
            let app = Smoke::for_matrix("matrix-no-writes", Some("clipboard_writes = false\n"), false);
            app.until_ready();
            let mut owner = clipboard_owner(&app, b"before");
            m.run(&app, 21, || {
                app.type_text("printf '\\033]52;c;aGk=\\a'; echo wrote-21\n");
                app.until("the write", |s| focused(s).is_some_and(|p| shows_line(p, "wrote-21")));
                assert_eq!(clipboard_text(&app), "before", "the program's write reached the clipboard");
            });
            drop(owner.stdin.take());
            let _ = owner.wait();
            drop(app);
        }

        // 13, 17, 18: Fcitx 5 with Mozc, the real input method.
        let mut app = Smoke::for_matrix("matrix-ime", None, true);
        app.until_ready();
        let t = std::cell::RefCell::new(mozc::keyboard(&app));
        // The focused pane: after a failed case the matrix opens a new one.
        let marked = |s: &Value| focused(s).map(|p| p["marked_text"].clone()).unwrap_or(Value::Null);
        let romaji = |word: &str| -> Vec<Tap> {
            word.chars()
                .map(|c| {
                    let code = match c {
                        'n' => N,
                        'i' => I,
                        'h' => H,
                        'o' => O,
                        _ => panic!("no code for {c}"),
                    };
                    (&[][..], 0, code)
                })
                .collect()
        };
        m.run(&app, 13, || mozc::conversion(&app, &mut t.borrow_mut()));
        m.run(&app, 17, || {
            let got = app.bytes_read("", 1, || {
                let keys = romaji("niho");
                t.borrow_mut().keys(&["n", "i", "h", "o"], &keys);
                app.until("にほ being composed", |s| marked(s) == "にほ");
                t.borrow_mut().keys(&["Escape"], &[(&[], 0, ESC)]);
                app.until("the composition cancelled", |s| marked(s).is_null());
                t.borrow_mut().keys(&["Escape"], &[(&[], 0, ESC)]);
            });
            assert_eq!(got, b"\x1b", "read {}", hex(&got));
        });
        // 18: another person drives (Kai, an editor of the session, handed
        // control: D26), so this pane watches.
        m.fresh(&app);
        let p = focused(&app.state()).unwrap().clone();
        let session = yori_client::SessionId::new(p["session"].as_str().unwrap());
        let (kai, here) = app.add_member_here("kai", &session, yori_client::Role::Editor);
        let mut at_kai = app.peers[kai].watch_on(&here, &TerminalId::new(p["terminal"].as_str().unwrap()), true);
        let kai_peer = &app.peers[kai];
        m.run(&app, 18, || {
            app.hand_over("kai");
            m6::hears(
                kai_peer,
                &mut at_kai,
                "he drives",
                |e| matches!(e, yori_client::Event::Driver(Some(m)) if m.is_you),
            );
            app.until("watching", |s| focused(s).is_some_and(|p| p["driving"] == false));
            let keys = romaji("nihon");
            t.borrow_mut().keys(&["n", "i", "h", "o", "n"], &keys);
            let s = app.state();
            assert!(marked(&s).is_null(), "a watching pane composed {}", marked(&s));
            // ⌘J takes it back (an owner takes).
            app.run("drive.take-or-hand-back");
            app.until("driving again", |s| focused(s).is_some_and(|p| p["driving"] == true));
            // Only what's typed after taking control reaches the program.
            let got = app.bytes_read("", 1, || t.borrow_mut().keys(&["Return"], &[(&[], 0, ENTER)]));
            assert_eq!(got, b"\r", "read {}", hex(&got));
        });
        drop(at_kai);
        drop(t);
        drop(app);

        m.rows.sort_by_key(|(case, _)| *case);
        let report: Vec<Value> = m.rows.iter().map(|(case, r)| json!({"case": case, "result": r})).collect();
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("input-matrix-{}.json", m.backend));
        std::fs::write(&path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
        let failed: Vec<&(u32, String)> = m.rows.iter().filter(|(_, r)| r.starts_with("fail")).collect();
        assert!(failed.is_empty(), "input matrix ({}): {failed:?}; all: {}", m.backend, path.display());
    }
}

// ---- Jump anywhere, settings, themes ----

impl Smoke {
    /// Click the labelled button `label` (its tooltip and accessible label).
    fn click(&self, label: &str) {
        let s = self.state();
        let Some(b) = s["buttons"].as_array().and_then(|b| b.iter().find(|b| b["label"] == label)) else {
            let labels: Vec<&str> = s["buttons"]
                .as_array()
                .map(|b| b.iter().filter_map(|b| b["label"].as_str()).collect())
                .unwrap_or_default();
            panic!("no button {label:?}; the buttons are {labels:?}");
        };
        let (x, y, w, h) = rect(&b["rect"]);
        self.input(json!([{"type": "pointer", "action": "click", "x": x + w / 2.0, "y": y + h / 2.0}]));
    }

    /// `settings.toml` as it is on disk.
    fn settings_file(&self) -> String {
        std::fs::read_to_string(self.config.join("settings.toml")).unwrap_or_default()
    }

    /// Replace `settings.toml` by hand, as an editor saving in place does.
    fn edit_settings(&self, text: &str) {
        std::fs::write(self.config.join("settings.toml"), text).unwrap();
    }
}

/// What Jump anywhere lists now.
fn jump_items(s: &Value) -> Vec<&Value> {
    s["jump"]["items"].as_array().map(|a| a.iter().collect()).unwrap_or_default()
}

/// The ids of the sessions the sidebar lists.
fn session_ids(s: &Value) -> Vec<&str> {
    s["sidebar"]["sessions"].as_array().map(|a| a.iter().filter_map(|x| x["id"].as_str()).collect()).unwrap_or_default()
}

/// The problems `state` reports in the person's files.
fn problems(s: &Value) -> Vec<&str> {
    s["problems"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default()
}

/// Jump anywhere: ⌘K lists this machine's sessions,
/// the open tabs and every command with its key; typing filters by
/// subsequence and never reaches the program; Enter runs a command or
/// goes to a session or tab, a click too; what was used last comes first;
/// a command that has no target fails with a message and changes nothing;
/// Escape closes; the query is bounded. Then it prints the model's 13
/// searches of 10,000 names as a JSON line, reported, not
/// judged: the unit test counts their work instead.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn jump() {
    let mut app = Smoke::new("jump");
    let first = app.until_ready()["focus"].as_str().unwrap().to_string();
    // A session of its own, listed by its own id (its terminal's is another).
    let terminal = app.start_elsewhere(Size::new(80, 24));
    app.input(json!([{"type": "focus", "focused": true}]));
    let holds = |x: &Value| x["terminals"].as_array().is_some_and(|t| t.iter().any(|t| t["id"] == terminal.as_str()));
    let s = app.until("the other session listed", |s| {
        s["sidebar"]["sessions"].as_array().is_some_and(|a| a.iter().any(holds))
    });
    let row = s["sidebar"]["sessions"].as_array().unwrap().iter().find(|x| holds(x)).unwrap().clone();
    let other = row["id"].as_str().unwrap().to_string();
    assert!(session_ids(&s).contains(&other.as_str()));
    let other_name = row["name"].as_str().unwrap().to_string();

    // ⌘K: everything the sidebar shows, the open tabs, every command and its key.
    app.key("cmd-k");
    let s = app.until("Jump anywhere open", |s| s["jump"].is_object());
    assert_eq!(s["jump"]["query"], "");
    let items = jump_items(&s);
    let kinds: Vec<&str> = items.iter().filter_map(|i| i["kind"].as_str()).collect();
    for kind in ["tab", "session", "command"] {
        assert!(kinds.contains(&kind), "no {kind} in {items:?}");
    }
    assert!(items.iter().any(|i| i["kind"] == "session" && i["id"] == other.as_str()), "{items:?}");
    let split = items.iter().find(|i| i["id"] == "pane.split-right").expect("Split right is listed");
    assert_eq!(split["title"], "Split right");
    assert_eq!(split["key"], if cfg!(target_os = "macos") { "⌘D" } else { "Ctrl+Shift+D" });
    assert!(items.iter().all(|i| i["id"] != "session.open"), "a command needing an argument isn't listed alone");

    // Typing filters by subsequence; none of it reaches the program.
    app.type_text("splrt");
    let s = app.until("the query typed", |s| s["jump"]["query"] == "splrt");
    assert_eq!(jump_items(&s)[0]["id"], "pane.split-right", "{:?}", jump_items(&s));
    assert!(!screen_rows(focused(&s).unwrap()).iter().any(|r| r.contains("splrt")), "the keys reached the shell");
    app.key("enter");
    let s = app.until("Split right ran", |s| s["jump"].is_null() && shown(s).len() == 2);
    let second = s["focus"].as_str().unwrap().to_string();
    assert_ne!(second, first);

    // A session, by part of its name: Enter opens it in a tab of its own.
    app.key("cmd-k");
    let part: String = other_name.chars().take(6).collect();
    app.type_text(&part);
    let s = app.until("the other session first", |s| {
        jump_items(s).first().is_some_and(|i| i["kind"] == "session" && i["id"] == other.as_str())
    });
    assert!(jump_items(&s).len() <= 50);
    app.key("enter");
    app.until("the other session's tab", |s| {
        s["jump"].is_null()
            && s["tabs"].as_array().is_some_and(|t| t.len() == 2)
            && focused(s).is_some_and(|p| p["terminal"] == terminal.as_str())
    });

    // A tab, clicked: the first tab is shown again, its focus kept.
    app.key("cmd-k");
    let s = app.until("Jump anywhere open again", |s| s["jump"].is_object());
    let tab = jump_items(&s).into_iter().find(|i| i["kind"] == "tab" && i["id"] == s["tabs"][0]["id"]).cloned();
    let tab = tab.unwrap_or_else(|| panic!("the first tab isn't listed: {}", s["jump"]));
    let (x, y, w, h) = rect(&tab["rect"]);
    app.input(json!([{"type": "pointer", "action": "click", "x": x + w / 2.0, "y": y + h / 2.0}]));
    app.until("the first tab shown", |s| s["jump"].is_null() && s["focus"] == second.as_str());

    // What was used last comes first within its group, with nothing
    // typed: "Sessions and tabs" before "Commands".
    app.key("cmd-k");
    let s = app.until("Jump anywhere open again", |s| s["jump"].is_object());
    let items = jump_items(&s);
    assert_eq!(items[0]["id"], tab["id"], "the tab just used first: {items:?}");
    assert_eq!(items[1]["id"], other.as_str(), "then the session: {items:?}");
    let place = |i: &Value| ["tab", "session", "terminal", "machine"].iter().any(|k| i["kind"] == *k);
    let commands = items.iter().position(|i| !place(i)).expect("commands listed");
    assert!(items[commands..].iter().all(|i| !place(i)), "every place before the commands: {items:?}");
    assert_eq!(items[commands]["id"], "pane.split-right", "the command used last first of them: {items:?}");
    // Arrows move through the list, wrapping.
    app.key("down");
    app.until("the second selected", |s| s["jump"]["selected"] == 1);
    app.key("up");
    app.key("up");
    let s = app.until("the last selected", |s| s["jump"]["selected"].as_u64().is_some_and(|n| n > 1));
    assert_eq!(s["jump"]["selected"].as_u64().unwrap() + 1, s["jump"]["count"].as_u64().unwrap().min(50));
    app.key("escape");
    app.until("closed", |s| s["jump"].is_null());

    // A command with no target says why and changes nothing.
    let before = app.state();
    app.key("cmd-k");
    app.type_text("show tab 9");
    app.until("Show tab 9 first", |s| jump_items(s).first().is_some_and(|i| i["id"] == "tab.select-9"));
    app.key("enter");
    let s = app.until("the refusal", |s| s["jump"]["message"].is_string());
    assert_eq!(s["jump"]["message"], "there's no tab 9");
    assert_eq!(s["active_tab"], before["active_tab"]);
    assert_eq!(s["tabs"].as_array().unwrap().len(), 2);

    // The query is bounded: a long run of keys is cut, and finds nothing.
    app.key("escape");
    app.key("cmd-k");
    app.type_text(&"x".repeat(300));
    let s = app.until("the query cut", |s| s["jump"]["query"].as_str().is_some_and(|q| q.len() == 200));
    assert_eq!(s["jump"]["count"], 0, "{}", s["jump"]);
    assert!(jump_items(&s).is_empty());
    // Backspace takes one back.
    app.key("backspace");
    app.until("one back", |s| s["jump"]["query"].as_str().is_some_and(|q| q.len() == 199));
    // ⌘K again closes it; the terminal has its keys back.
    app.key("cmd-k");
    app.until("closed", |s| s["jump"].is_null());
    app.type_text("echo after-$((40+2))\n");
    app.until("the shell answered", |s| focused(s).is_some_and(|p| shows_line(p, "after-42")));

    // While it's open, nothing of the pointer reaches a program, even one
    // that asked for every motion (?1003): the first report the program
    // reads is the move made after the card closed.
    let (x0, y0) = cell_point(&app, 2.0, 2.0);
    let (x1, y1) = cell_point(&app, 6.0, 3.0);
    let report = b"\x1b[<35;7;4M";
    let got = app.bytes_read("\\033[?1003h\\033[?1006h", report.len(), || {
        app.key("cmd-k");
        app.until("open", |s| s["jump"].is_object());
        app.input(json!([
            {"type": "pointer", "action": "move", "x": x0, "y": y0},
            {"type": "pointer", "action": "move", "x": x0 + 40.0, "y": y0 + 30.0},
            {"type": "scroll", "x": x0, "y": y0, "rows": -3},
            {"type": "pointer", "action": "move", "x": x0, "y": y0},
        ]));
        app.key("escape");
        app.until("closed", |s| s["jump"].is_null());
        app.input(json!([{"type": "pointer", "action": "move", "x": x1, "y": y1}]));
    });
    assert_eq!(got, report, "{}", hex(&got));

    // A button held when the card opens: the program hears it released
    // there and then (so it isn't left dragging, ?1002), and nothing of
    // the real release, made under the card; a click after it closed is
    // the next thing it reads.
    let want = b"\x1b[<0;3;3M\x1b[<0;3;3m\x1b[<0;7;4M\x1b[<0;7;4m";
    let got = app.bytes_read("\\033[?1003l\\033[?1002h\\033[?1006h", want.len(), || {
        app.input(json!([{"type": "pointer", "action": "down", "x": x0, "y": y0}]));
        app.key("cmd-k");
        app.until("open", |s| s["jump"].is_object());
        app.input(json!([{"type": "pointer", "action": "up", "x": x0 + 40.0, "y": y0}]));
        app.key("escape");
        app.until("closed", |s| s["jump"].is_null());
        app.input(json!([{"type": "pointer", "action": "click", "x": x1, "y": y1}]));
    });
    assert_eq!(got, want, "{}", hex(&got));
    drop(app);
    jump_search_time();
}

/// The time of the model's searches that its unit test counts the work of:
/// 10,000 sessions named `session-<i>-` and 300 `x`s, one
/// search on opening and one a character of `session-9999`, in this
/// build, printed as a JSON line.
fn jump_search_time() {
    use yori_app::language::Theirs;
    use yori_app::model::jump::{Item, Jump, MAX_CANDIDATES, Target};
    let names: Vec<Item> = (0..MAX_CANDIDATES)
        .map(|i| {
            let id = format!("session-{i}-{}", "x".repeat(300));
            Item {
                target: Target::Session { machine: "m".into(), session: id.clone() },
                title: Theirs::name(id).into(),
                detail: Some(Theirs::name("session").into()),
                key: None,
                runs: None,
            }
        })
        .collect();
    let mut searches = Vec::new();
    let started = Instant::now();
    let languages = yori_app::language::Languages::default();
    let mut jump = Jump::new(names, &[], &languages);
    searches.push(started.elapsed());
    for c in "session-9999".chars() {
        let at = Instant::now();
        jump.type_text(&c.to_string(), &[]);
        searches.push(at.elapsed());
    }
    let ms = |d: Duration| (d.as_secs_f64() * 1e5).round() / 100.0;
    eprintln!(
        "{}",
        json!({
            "check": "jump",
            "names": MAX_CANDIDATES,
            "searches": searches.len(),
            "search_ms": ms(started.elapsed()),
            "slowest_ms": ms(searches.iter().copied().max().unwrap()),
            "build": if cfg!(debug_assertions) { "debug" } else { "release" },
        })
    );
    let best = jump.result(0).map(|i| i.target.id());
    assert!(best.as_deref().is_some_and(|id| id.starts_with("session-9999-")), "{best:?}");
}

/// Settings: ⌘, opens the settings tab; a choice in the
/// form is written atomically, only what differs from the defaults, the
/// person's other lines and comments kept, and says "saved" only once
/// written; the window and every pane follow at once (Option as Alt, the
/// window's too); edits by hand apply as the file changes; a bad value
/// is reported with its line while the rest applies; a file that isn't
/// TOML changes nothing and is never written over; a write that fails
/// says so and changes nothing; the Sounds switch (the sound
/// rows made one) is written and plays nothing, through the harness's
/// stand-in player; ⌘W closes the tab. The rows are in their sections: it opens
/// on General, and a section's button shows it.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn settings() {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let mut app =
        Smoke::build("settings", Some("# mine\nterminal_font_size = 14\n"), (1200.0, 800.0), &[], false, false);
    // The harness's stand-in sound player: what the app plays, by name, one
    // a line (no sound reaches the desktop).
    let heard = app.root.join("heard");
    let player = app.root.join("sound-player");
    std::fs::write(&player, format!("#!/bin/sh\necho \"$1\" >> '{}'\n", heard.display())).unwrap();
    std::fs::set_permissions(&player, std::fs::Permissions::from_mode(0o755)).unwrap();
    app.set_env("YORI_TEST_SOUND_PLAYER", &player.display().to_string());
    app.launch();
    let terminal = app.until_ready()["focus"].as_str().unwrap().to_string();
    let file = app.config.join("settings.toml");
    let cell = app.state()["cell"]["height"].as_f64().unwrap();

    app.key("cmd-,");
    let s = app.until("the settings tab", |s| s["settings"]["tab"].is_string());
    assert_eq!(s["focus"], s["settings"]["tab"], "shown and focused");
    let tab = s["tabs"].as_array().unwrap().iter().find(|t| t["shown"] == true).unwrap();
    assert_eq!(tab["title"], "Settings");
    assert_eq!(s["settings"]["values"]["terminal_font_size"], 14.0);
    assert_eq!(s["settings"]["values"]["theme"], "dark");
    assert_eq!(s["settings"]["file"], file.display().to_string());
    assert_eq!(s["settings"]["section"], "general", "it opens on General");
    // ⌘, again goes to the same tab.
    app.key("cmd-,");
    assert_eq!(app.state()["tabs"].as_array().unwrap().len(), 2);
    app.click("Settings: Terminal");
    app.until("the Terminal section", |s| s["settings"]["section"] == "terminal");

    // A choice: written after the person's own lines, which stay, then "saved".
    let inode = std::fs::metadata(&file).unwrap().ino();
    app.click("Cursor: Bar");
    app.until("saved", |s| s["settings"]["status"] == "saved" && s["settings"]["values"]["cursor_style"] == "bar");
    assert_eq!(app.settings_file(), "# mine\nterminal_font_size = 14\ncursor_style = \"bar\"\n");
    assert_ne!(std::fs::metadata(&file).unwrap().ino(), inode, "written to a new file and renamed over");
    // Every pane's default cursor follows.
    app.key("cmd-1");
    app.until("the terminal's cursor a bar", |s| {
        pane(s, &terminal).is_some_and(|p| p["shown"] == true && p["drawn"]["cursor"]["shape"] == "bar")
    });
    app.key("cmd-,");
    let s = app.until("the settings tab again", |s| s["focus"] == s["settings"]["tab"]);
    assert_eq!(s["settings"]["section"], "terminal", "the section chosen is kept");
    // Back to the default: the line goes, so a changed default reaches you.
    app.click("Cursor: Block");
    app.until("block again", |s| s["settings"]["values"]["cursor_style"] == "block");
    app.until("written", |_| app.settings_file() == "# mine\nterminal_font_size = 14\n");

    // Option as Alt: the setting and what the window was told, together.
    app.click("Option as Alt: Left");
    let s = app.until("left", |s| s["settings"]["values"]["option_as_alt"] == "left");
    assert_eq!(s["window"]["option_as_alt"], "left");

    // By hand: applied as the file changes, the window never focused.
    app.edit_settings("# mine\nterminal_font_size = 15\nui_font_size = 14\noption_as_alt = \"left\"\n");
    let s = app.until("the hand edit applied", |s| {
        s["settings"]["values"]["terminal_font_size"] == 15.0 && s["settings"]["values"]["ui_font_size"] == 14.0
    });
    assert!(s["cell"]["height"].as_f64().unwrap() > cell, "the terminal cell grew: {}", s["cell"]);

    // A bad value: reported with its line; the rest applies, and the bad
    // setting keeps what it was.
    app.edit_settings("terminal_font_size = 16\noption_as_alt = \"sideways\"\n");
    let s = app.until("the bad value reported", |s| problems(s).iter().any(|p| p.starts_with("settings.toml line 2:")));
    let v = &s["settings"]["values"];
    assert_eq!(v["terminal_font_size"], 16.0);
    assert_eq!(v["ui_font_size"], 13.0, "taken out of the file: the default again");
    assert_eq!(v["option_as_alt"], "left", "kept");
    assert_eq!(s["window"]["option_as_alt"], "left");

    // Not TOML (a half-written file): nothing changes, and it says where.
    app.edit_settings("terminal_font_size = 12\ncursor_style = \"ba");
    let s = app.until("the broken file reported", |s| {
        problems(s).iter().any(|p| p.starts_with("settings.toml line 2:"))
            && !problems(s).iter().any(|p| p.contains("option_as_alt"))
    });
    assert_eq!(s["settings"]["values"]["terminal_font_size"], 16.0, "the last settings stand");
    // The form never writes over a file it can't read.
    app.click("Cursor: Underline");
    let s = app.until("refused", |s| s["settings"]["status"].as_str().is_some_and(|t| t.starts_with("couldn't save")));
    assert_eq!(s["settings"]["values"]["cursor_style"], "block");
    assert_eq!(app.settings_file(), "terminal_font_size = 12\ncursor_style = \"ba");

    // Fixed: the problem goes and the file's settings apply.
    app.edit_settings("terminal_font_size = 12\n");
    let s = app.until("fixed", |s| problems(s).is_empty() && s["settings"]["values"]["terminal_font_size"] == 12.0);
    assert_eq!(s["settings"]["values"]["option_as_alt"], "off");
    assert_eq!(s["window"]["option_as_alt"], "off");

    // A write that fails says so, and the setting stays as it was.
    std::fs::set_permissions(&app.config, std::fs::Permissions::from_mode(0o500)).unwrap();
    // The switch says what it is now; a click turns it the other way.
    app.click("Cursor blinks: on");
    let s = app.until("the failed write", |s| {
        s["settings"]["status"].as_str().is_some_and(|t| t.starts_with("couldn't save"))
    });
    std::fs::set_permissions(&app.config, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(s["settings"]["values"]["cursor_blink"], true);
    assert_eq!(app.settings_file(), "terminal_font_size = 12\n");

    // Sounds, one switch in Agents & sounds: off is written
    // and plays nothing, and on again takes the line out.
    let s = app.state();
    assert_eq!(s["sounds"]["plays_with"], "stand-in", "{}", s["sounds"]);
    let played = s["sounds"]["played"].clone();
    app.click("Settings: Agents & sounds");
    let s = app.until("the Sounds switch in view", |s| {
        s["settings"]["section"] == "agents"
            && yori_automation::state::button(s, "Sounds: on").is_some_and(|b| {
                let r = rect(&b["rect"]);
                r.3 > 10.0 && r.1 + r.3 <= s["window"]["height"].as_f64().unwrap()
            })
    });
    assert_eq!(s["settings"]["values"]["sounds"], true);
    app.click("Sounds: on");
    let s = app.until("sounds off", |s| s["settings"]["values"]["sounds"] == false);
    app.until("written", |_| app.settings_file() == "terminal_font_size = 12\nsounds = false\n");
    assert_eq!(s["sounds"]["played"], played, "the switch plays nothing");
    app.click("Sounds: off");
    let s = app.until("sounds on", |s| s["settings"]["values"]["sounds"] == true);
    app.until("taken out", |_| app.settings_file() == "terminal_font_size = 12\n");
    assert_eq!(s["sounds"]["played"], played);
    assert_eq!(std::fs::read_to_string(&heard).unwrap_or_default(), "", "the stand-in heard nothing");
    let s = sound_lists(&app, &heard);
    eprintln!("{}", json!({"check": "settings", "sounds": s["sounds"]}));

    // The settings tab closes like a pane.
    app.key("cmd-w");
    let s = app.until("closed", |s| s["settings"]["tab"].is_null());
    assert_eq!(s["tabs"].as_array().unwrap().len(), 1);
}

/// The sound rows' drop-down lists, from Agents & sounds shown,
/// the Sounds switch on and nothing heard yet: each list opens under its
/// own button, another row's button takes its place in one click, a pick
/// is written and heard once (picked already or not, the switch off or
/// not, by a click or by ↓ and Enter), Off is written and heard not, and
/// a list closes once another tab is shown. The state then; the settings
/// tab shown again after.
fn sound_lists(app: &Smoke, heard: &std::path::Path) -> Value {
    let s = app.state();
    assert_eq!(s["sounds"]["system"], json!(["harness-chime", "harness-ping"]), "a harness build's own");
    let played = |s: &Value| s["sounds"]["played"].as_u64().unwrap();
    let before = played(&s);
    // A row's button, whatever it shows.
    let click_button = |row: &str| {
        let s = app.state();
        let b = yori_automation::state::button(&s, &format!("{row}: "));
        app.click_rect(&b.unwrap_or_else(|| panic!("no {row}: {:?}", yori_automation::state::labels(&s)))["rect"]);
    };
    // Each list under its own button, not the last drop-down drawn.
    let under_its_button = |s: &Value, row: &str| {
        let button = yori_automation::state::button(s, &format!("{row}: ")).expect("its button");
        let first = yori_automation::state::button(s, &format!("{row} option: Off")).expect("its Off row");
        let ((bx, by, _, bh), (fx, fy, _, _)) = (rect(&button["rect"]), rect(&first["rect"]));
        assert!(fy > by + bh && fy < by + bh + 20.0 && (fx - bx).abs() < 10.0, "{first} under {button}");
    };
    click_button("Needs you sound");
    let s = app.until("Needs you sound's list", |s| s["dropdown"]["row"] == "needs_you_sound");
    let items = s["dropdown"]["items"].as_array().unwrap();
    assert_eq!(items[..3], [json!("Off"), json!("harness-chime"), json!("harness-ping")], "{items:?}");
    under_its_button(&s, "Needs you sound");
    // Another row's button (above it: the list covers the rows below): its
    // list in place, in one click.
    click_button("Bell sound");
    let s = app.until("Bell sound's list", |s| s["dropdown"]["row"] == "bell_sound");
    under_its_button(&s, "Bell sound");
    app.key("escape");
    app.until("closed", |s| s["dropdown"].is_null());

    let pick = |row: &str, option: &str| {
        click_button(row);
        app.until("the list open", |s| !s["dropdown"].is_null());
        app.click(&format!("{row} option: {option}"));
        app.until("the list closed", |s| s["dropdown"].is_null());
    };
    pick("Bell sound", "harness-chime");
    let s = app.until("written", |s| s["settings"]["values"]["bell_sound"] == "harness-chime");
    assert_eq!(played(&s), before + 1, "heard once");
    assert_eq!(yori_automation::state::button(&s, "Bell sound: ").unwrap()["label"], "Bell sound: harness-chime");
    pick("Bell sound", "harness-chime");
    app.until("heard again, picked already", |s| played(s) == before + 2);
    app.click("Sounds: on");
    app.until("sounds off", |s| s["settings"]["values"]["sounds"] == false);
    pick("Finished sound", "harness-ping");
    let s = app.until("written", |s| s["settings"]["values"]["finished_sound"] == "harness-ping");
    assert_eq!(played(&s), before + 3, "heard with the switch off");
    pick("Bell sound", "Off");
    let s = app.until("off written", |s| s["settings"]["values"]["bell_sound"] == "off");
    assert_eq!(played(&s), before + 3, "Off plays nothing");
    // By the keys: ↓ from Off, then Enter.
    click_button("Bell sound");
    app.until("open on Off", |s| s["dropdown"]["row"] == "bell_sound" && s["dropdown"]["selected"] == 0);
    app.key("down");
    app.until("on harness-chime", |s| s["dropdown"]["selected"] == 1);
    app.key("enter");
    let s = app.until("written by Enter", |s| {
        s["dropdown"].is_null() && s["settings"]["values"]["bell_sound"] == "harness-chime"
    });
    assert_eq!(played(&s), before + 4, "heard once");
    wait_until(WAIT, "the stand-in heard each", || {
        let got = std::fs::read_to_string(heard).unwrap_or_default();
        if got == "harness-chime\nharness-chime\nharness-ping\nharness-chime\n" { Ok(()) } else { Err(got) }
    });

    // A list open when another tab is shown, by something other than its
    // own keys: it closes.
    click_button("Needs you sound");
    app.until("the list open", |s| s["dropdown"]["row"] == "needs_you_sound");
    app.run("tab.select-1");
    let s = app.until("no list open", |s| s["focus"] != s["settings"]["tab"] && s["dropdown"].is_null());
    app.key("cmd-,");
    app.until("the settings tab again", |s| s["focus"] == s["settings"]["tab"]);
    s
}

/// Themes: switching (here through Jump anywhere)
/// changes the window and every pane's default colours and palette at
/// once, while colours a program set itself stay; a program that asked
/// hears the scheme changed; programs' colour and scheme queries are
/// answered with the theme's; "system" follows the OS; a theme of your
/// own applies, and again as its file changes.
#[test]
#[ignore = "needs a display server: just app-smoke"]
fn theme() {
    let app = Smoke::with_settings("theme", Some("cursor_blink = false\n"), (1200.0, 800.0), &[]);
    let first = app.until_ready()["focus"].as_str().unwrap().to_string();
    let s = app.state();
    assert_eq!(s["theme"]["name"], "Yori Dark");
    assert_eq!(s["theme"]["scheme"], "dark");
    let dark_window = s["theme"]["ui"]["window"].as_str().unwrap().to_string();
    let dark_bg = s["theme"]["look"]["background"].as_str().unwrap().to_string();
    assert_eq!(pane(&s, &first).unwrap()["drawn"]["colors"]["background"], dark_bg.as_str());

    // One program colours text from the palette and sets colour 1 itself.
    app.write_home(
        "colours.sh",
        b"printf '\\033]4;1;rgb:12/34/56\\033\\\\\\033[31mOWN\\033[m \\033[32mTHEMED\\033[m\\n'\n",
    );
    app.type_text("clear; sh colours.sh\n");
    app.until("the colours drawn", |s| pane(s, &first).is_some_and(|p| drew_line(p, "OWN THEMED")));
    let s = app.styled_state();
    let runs = runs_of(pane(&s, &first).unwrap(), "OWN");
    assert_eq!(run(&runs, "OWN")["fg"], "#123456");
    let dark_green = run(&runs, "THEMED")["fg"].as_str().unwrap().to_string();
    assert_eq!(dark_green, "#4CC38A");
    // Another sets its own default background (OSC 11).
    app.run("pane.split-right");
    let s = app.until("a second pane at a prompt", |s| {
        shown(s).len() == 2 && focused(s).is_some_and(|p| p["id"] != first.as_str() && shows(p, "$"))
    });
    let second = s["focus"].as_str().unwrap().to_string();
    app.type_text("printf '\\033]11;rgb:20/30/40\\033\\\\'; clear\n");
    app.until("its own background", |s| {
        pane(s, &second).is_some_and(|p| p["drawn"]["colors"]["background"] == "#203040")
    });

    // Switch through Jump anywhere.
    app.key("cmd-k");
    app.type_text("yori light");
    app.until("the light theme first", |s| {
        jump_items(s).first().is_some_and(|i| i["kind"] == "theme" && i["id"] == "light")
    });
    app.key("enter");
    let s = app.until("Yori Light", |s| s["theme"]["name"] == "Yori Light");
    assert_eq!(s["theme"]["scheme"], "light");
    let light_bg = s["theme"]["look"]["background"].as_str().unwrap().to_string();
    assert_ne!(s["theme"]["ui"]["window"], dark_window.as_str());
    assert_ne!(light_bg, dark_bg);
    let s = app.until("every pane's defaults follow", |s| {
        pane(s, &first).is_some_and(|p| p["drawn"]["colors"]["background"] == light_bg.as_str())
    });
    assert_eq!(pane(&s, &second).unwrap()["drawn"]["colors"]["background"], "#203040", "the program's own stays");
    let s = app.styled_state();
    let runs = runs_of(pane(&s, &first).unwrap(), "OWN");
    assert_eq!(run(&runs, "OWN")["fg"], "#123456", "the program's own colour 1 stays");
    assert_ne!(run(&runs, "THEMED")["fg"], dark_green.as_str(), "the theme's green follows");
    // It's the setting now: written to settings.toml.
    app.until("the setting written", |_| app.settings_file().contains("theme = \"light\""));
    // The card closed once it was saved.
    app.until("Jump anywhere closed", |s| s["jump"].is_null());

    // A pick that can't be saved says so in the card, which stays open,
    // and in the sidebar's footer; the theme stays.
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&app.config, std::fs::Permissions::from_mode(0o500)).unwrap();
        app.key("cmd-k");
        app.type_text("yori dark");
        app.until("the dark theme first", |s| {
            jump_items(s).first().is_some_and(|i| i["kind"] == "theme" && i["id"] == "dark")
        });
        app.key("enter");
        let s = app.until("the failed save", |s| {
            s["jump"]["message"].as_str().is_some_and(|m| m.starts_with("couldn't save"))
        });
        std::fs::set_permissions(&app.config, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(s["message"].as_str().is_some_and(|m| m.starts_with("couldn't save")), "{}", s["message"]);
        assert_eq!(s["theme"]["name"], "Yori Light");
        app.key("escape");
        app.until("closed", |s| s["jump"].is_null());
    }

    // A program that asked (mode 2031) hears the scheme change.
    app.run("pane.previous");
    app.until("the first pane focused", |s| s["focus"] == first.as_str());
    let report = app.bytes_read("\\033[?2031h", 9, || {
        let r = app.try_run("theme.switch", &["dark"]);
        assert_eq!(r["ok"], true, "{r}");
    });
    assert_eq!(report, b"\x1b[?997;1n", "{}", hex(&report));
    // Its queries are answered by the app with the theme's: the scheme, and the background.
    let scheme = app.bytes_read("\\033[?996n", 9, || {});
    assert_eq!(scheme, b"\x1b[?997;1n", "{}", hex(&scheme));
    let want = format!("\x1b]11;rgb:{0}{0}/{1}{1}/{2}{2}\x1b\\", &dark_bg[1..3], &dark_bg[3..5], &dark_bg[5..7]);
    let bg = app.bytes_read("\\033]11;?\\033\\\\", want.len(), || {});
    assert_eq!(String::from_utf8_lossy(&bg).to_lowercase(), want.to_lowercase(), "{}", hex(&bg));

    // "system" follows the OS's appearance.
    let r = app.try_run("theme.switch", &["system"]);
    assert_eq!(r["ok"], true, "{r}");
    app.input(json!([{"type": "appearance", "dark": false}]));
    app.until("light from the OS", |s| s["theme"]["name"] == "Yori Light" && s["theme"]["choice"] == "system");
    app.input(json!([{"type": "appearance", "dark": true}]));
    app.until("dark from the OS", |s| s["theme"]["name"] == "Yori Dark");

    // A theme of your own, and again as its file changes.
    std::fs::create_dir_all(app.config.join("themes")).unwrap();
    let mine = app.config.join("themes/mine.toml");
    std::fs::write(&mine, "name = \"Mine\"\n[ui]\nwindow = \"#202020\"\n[look]\nbackground = \"#101830\"\n").unwrap();
    app.until("listed", |s| {
        s["settings"]["themes"].as_array().is_some_and(|t| t.iter().any(|t| t["id"] == "mine" && t["name"] == "Mine"))
    });
    let r = app.try_run("theme.switch", &["mine"]);
    assert_eq!(r["ok"], true, "{r}");
    app.until("mine", |s| {
        s["theme"]["name"] == "Mine"
            && s["theme"]["ui"]["window"] == "#202020"
            && pane(s, &first).is_some_and(|p| p["drawn"]["colors"]["background"] == "#101830")
    });
    std::fs::write(&mine, "name = \"Mine\"\n[ui]\nwindow = \"#303030\"\n[look]\nbackground = \"#101830\"\n").unwrap();
    app.until("mine, edited", |s| s["theme"]["ui"]["window"] == "#303030");
    // A theme that isn't there is refused, and nothing changes.
    let r = app.try_run("theme.switch", &["nope"]);
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(app.state()["theme"]["name"], "Mine");
}
