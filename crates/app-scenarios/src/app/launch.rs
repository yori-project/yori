//! Starting an app: its own folders and stand-in `yori`, the process group the
//! watchdog guards, and the wait until its socket answers and it has done
//! launching on its machine.

use super::files::FIRST_SETTINGS;
use super::{App, POLL, TEST_CATALOG};
use crate::app_binary::app_binary;
use crate::display::{self, Display, signal_group};
use crate::older_app;
use anyhow::{Context as _, Result, anyhow, bail};
use serde_json::{Value, json};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use yori_automation::AppSocket;
use yori_scenario::AppRecord;
use yori_scenario::Machine;
use yori_scenario::Tracker;

/// How long the app may take to open its socket and reach its daemon
/// (one that ends sooner fails at once): generous, as a debug build reads
/// in much of its binary first, which a loaded machine can hold up for
/// many seconds. The run's own limit still bounds the whole story.
const OPENS_WITHIN: Duration = Duration::from_secs(60);

fn panel_fixtures() -> std::ffi::OsString {
    std::env::var_os("YORI_TEST_PANEL")
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../app/tests/fixtures").into())
}

impl App {
    /// The app of `person` at `machine`, not open yet, in
    /// `<root>/app_<person>_<machine>`; `run_yori` is the run's `yori`,
    /// which its stand-in runs for `yori connect`.
    #[allow(clippy::too_many_arguments)] // whose, where, and what it runs with
    pub fn new(
        person: &str,
        machine: &Machine,
        root: &Path,
        run_yori: &Path,
        slot: usize,
        window: Option<(f64, f64)>,
        display: Arc<Display>,
        tracker: Tracker,
    ) -> Result<App> {
        let window = window.unwrap_or(display::WINDOW);
        if window.0 > display::MOST.0 || window.1 > display::MOST.1 || window.0 < 640.0 || window.1 < 400.0 {
            bail!(
                "an app's window is from 640 × 400 to {} × {}, not {} × {}",
                display::MOST.0,
                display::MOST.1,
                window.0,
                window.1
            );
        }
        if slot >= display::APPS {
            bail!("a run has at most {} apps, and {person}'s would be one more", display::APPS);
        }
        let dir = root.join(format!("app_{person}_{}", machine.name()));
        for sub in ["app", "config", "home", "data", "cache", "state"] {
            make_private(&dir.join(sub))?;
        }
        let yori = dir.join("yori");
        let ssh = yori_scenario::SshSetup::wrapper(root);
        std::fs::write(&yori, no_daemon(run_yori, &ssh)?).context("writing the app's stand-in yori")?;
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&yori, std::fs::Permissions::from_mode(0o700))?;
        }
        // The test catalog: the shipped one, and the stand-ins;
        // its editor is the stand-in (never a real editor).
        std::fs::write(dir.join("catalog.toml"), TEST_CATALOG).context("writing the app's test catalog")?;
        std::fs::write(dir.join("config/settings.toml"), FIRST_SETTINGS).context("writing the app's settings")?;
        // A layout with no tabs, which opens as a first launch does, its
        // window in a place of its own on the display.
        let (x, y) = display::place(slot);
        let layout = json!({
            "version": 1,
            "window": {"width": window.0, "height": window.1, "x": x as i64, "y": y as i64,
                       "sidebar_width": 260.0, "sidebar_visible": true},
            "tabs": [],
            "active": 0,
        });
        std::fs::write(dir.join("app/layout.json"), layout.to_string()).context("writing the app's layout.json")?;
        // Replies may take `yori_automation::REPLY_WITHIN` (40 s): longer
        // than the app gives a request on its event loop.
        let socket = AppSocket::in_app_home(&dir.join("app"));
        Ok(App {
            person: person.into(),
            machine: machine.clone(),
            dir,
            socket,
            display,
            tracker,
            environment: Mutex::default(),
            program: Mutex::default(),
            child: Mutex::new(None),
            last: Mutex::new(None),
            kept: Mutex::new(AppRecord::default()),
        })
    }

    /// Start it, and wait until its socket answers and it has reached its
    /// machine's daemon.
    pub async fn open(&self) -> Result<()> {
        if self.is_open() {
            bail!("{}'s app is already open", self.person);
        }
        // With no daemon of its own machine there is none to reach first, nor
        // a first tab to come.
        let remote_only = self.environment.lock().unwrap().contains_key("YORI_REMOTE_ONLY");
        if !remote_only && !self.machine.is_up() {
            bail!("{}'s daemon isn't running, so {} can't open the app there", self.machine.name(), self.person);
        }
        let bin = self.program().await?;
        let compared_as = the_runs_yori_version().await?;
        let log = std::fs::OpenOptions::new().create(true).append(true).open(self.log()).context("the app's log")?;
        let dir = &self.dir;
        let mut command = Command::new(&bin);
        command
            .env_clear()
            // The short timers, as the harness (`yori_proto::timers`), and the mark
            // of a test's daemon, which alone takes them.
            .envs(yori_proto::timers::pass_on())
            .env(yori_proto::test_started::TEST_STARTED_VAR, "1")
            .env("HOME", dir.join("home"))
            .env("PATH", "/usr/bin:/bin")
            .env("SHELL", "/bin/sh")
            .env("USER", &self.person)
            .env("LANG", "C.UTF-8")
            .env("YORI_HOME", self.machine.home())
            .envs([yori_scenario::a_client_on_loopback(self.machine.home())])
            .env("YORI_APP_HOME", dir.join("app"))
            .env("YORI_CONFIG_HOME", dir.join("config"))
            .env("YORI_APP_YORI", dir.join("yori"))
            .env("XDG_DATA_HOME", dir.join("data"))
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("XDG_CACHE_HOME", dir.join("cache"))
            .env("XDG_STATE_HOME", dir.join("state"))
            // Its window opens without taking the keyboard focus.
            .env("YORI_APP_BACKGROUND", "1")
            // The stand-in agent after the shipped catalog.
            .env("YORI_TEST_CATALOG", dir.join("catalog.toml"))
            .env("YORI_TEST_PANEL", panel_fixtures())
            // The release it is tested with, which it compares its machines
            // with in place of its own version: the
            // version of the `yori` every machine runs.
            .env("YORI_TEST_APP_RELEASE", compared_as)
            // Every `yori` it starts fetches releases from the run's host.
            .envs(self.machine.releases_env())
            .envs(&*self.environment.lock().unwrap())
            .envs(self.display.env().iter().map(|(k, v)| (k, v)))
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .process_group(0);
        let mut child = command.spawn().with_context(|| format!("starting {}", bin.display()))?;
        let pid = child.id();
        if let Err(e) = self.tracker.guard(pid) {
            signal_group(pid, libc::SIGKILL);
            let _ = child.wait();
            return Err(e);
        }
        *self.child.lock().unwrap() = Some(child);
        let started = Instant::now();
        self.socket_answers(started).await?;
        let left = OPENS_WITHIN.saturating_sub(started.elapsed()).max(Duration::from_secs(1));
        self.until(left, |s| (s["daemon"]["state"] == "connected").then_some(()))
            .await
            .map_err(|seen| anyhow!("{}'s app didn't reach {}'s daemon: {seen}", self.person, self.machine.name()))?;
        let left = OPENS_WITHIN.saturating_sub(started.elapsed()).max(Duration::from_secs(1));
        self.until(left, |s| (remote_only || launched(s)).then_some(())).await.map_err(|seen| {
            anyhow!("{}'s app didn't list the sessions of its tabs on {}: {seen}", self.person, self.machine.name())
        })
    }
}

impl App {
    /// From its next start on it is the last release that knows only
    /// `layout.json` ([`older_app`]).
    pub async fn installs_the_older_app(&self) -> Result<()> {
        let program = older_app::unpacked(self.dir.join("older")).await?;
        *self.program.lock().unwrap() = Some(program);
        Ok(())
    }

    /// From its next start on it is the app under test.
    pub fn installs_this_app(&self) {
        *self.program.lock().unwrap() = None;
    }

    /// The program it is started from.
    async fn program(&self) -> Result<PathBuf> {
        let older = self.program.lock().unwrap().clone();
        match older {
            Some(program) => Ok(program),
            None => app_binary().await,
        }
    }

    /// Wait until its socket answers, the app being started at `started`.
    async fn socket_answers(&self, started: Instant) -> Result<()> {
        while !self.socket.answers() {
            if !self.is_open() {
                bail!("{}'s app ended before its socket answered; it said:\n{}", self.person, self.log_tail());
            }
            if started.elapsed() > OPENS_WITHIN {
                bail!(
                    "{}'s app's socket didn't answer within {} s; it said:\n{}",
                    self.person,
                    OPENS_WITHIN.as_secs(),
                    self.log_tail()
                );
            }
            tokio::time::sleep(POLL).await;
        }
        Ok(())
    }
}

/// What the app is given as its `yori`: it refuses, so the app never
/// starts a daemon the harness didn't (the CLI's rule).
/// Each time it is run it says so in `yori.asked` beside it. `yori connect`
/// alone (Add a machine's SSH install) is passed on to the
/// run's `yori`, with the run's ssh (`ssh`, as `YORI_SSH`: never
/// `~/.ssh`), as a CLI person's `yori connect` is run.
fn no_daemon(yori: &Path, ssh: &Path) -> Result<String> {
    let quoted = |p: &Path| {
        let p = p.to_str().filter(|p| !p.contains('\'')).ok_or_else(|| anyhow!("{} can't be quoted", p.display()))?;
        Ok::<_, anyhow::Error>(format!("'{p}'"))
    };
    Ok(format!(
        "#!/bin/sh\n\
         echo \"$*\" >> \"$(dirname \"$0\")/yori.asked\"\n\
         if [ \"$1\" = connect ]; then YORI_SSH={} exec {} \"$@\"; fi\n\
         echo \"yori: the scenario harness starts this machine's daemon; the app may not\" >&2\n\
         exit 1\n",
        quoted(ssh)?,
        quoted(yori)?
    ))
}

/// The version of the `yori` every machine of the run runs, as builds hold
/// it (`0.4.38+acc8b52`).
async fn the_runs_yori_version() -> Result<String> {
    let yori = yori_scenario::yori_binary().await?;
    tokio::task::spawn_blocking(move || yori_scenario::version_of(&yori)).await?
}

fn make_private(dir: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    Ok(())
}

/// Whether the app has done launching on its machine (`state`): it has a
/// tab, and every tab of a session on its own machine has that session's
/// row in the sidebar. A first launch opens a tab with a new session once
/// the machine has answered, and the session's row comes with the next
/// list, above every other machine's rows: a click on one of those before
/// it comes would land on whatever the row moved down onto. While
/// that tab's terminal is still starting its session isn't made, so the
/// tab is in no session yet (`group` null) and nothing says a row is to
/// come: it has launched once no tab's terminal is starting (S-056's
/// flake: a drag picked up a pin that the row then moved down).
fn launched(s: &Value) -> bool {
    let Some(tabs) = s["tabs"].as_array().filter(|t| !t.is_empty()) else { return false };
    if tabs.iter().any(|t| t["state"] == "starting") {
        return false;
    }
    let Some(local) = s["sidebar"]["machines"].as_array().and_then(|m| m.iter().find(|m| m["kind"] == "local")) else {
        return false;
    };
    let rows = s["sidebar"]["sessions"].as_array();
    tabs.iter().filter(|t| t["group"]["machine"] == local["id"] && t["group"]["session"].is_string()).all(|t| {
        rows.is_some_and(|r| r.iter().any(|r| r["machine"] == local["id"] && r["id"] == t["group"]["session"]))
    })
}

#[cfg(test)]
mod tests;
