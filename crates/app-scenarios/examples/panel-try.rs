//! Interactive panel on the caller's private display. No daemon or saved layout.

use anyhow::{Result, bail, ensure};
use std::env;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use yori_automation::AppSocket;
#[path = "panel-try/proof.rs"]
mod proof;

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let app = args.next().ok_or_else(|| anyhow::anyhow!("expected an app binary"))?;
    let mut command = Command::new(fs::canonicalize(app)?);
    command.env_clear();
    let mode = args.next().and_then(|source| source.into_string().ok());
    match mode.as_deref() {
        Some("fixture" | "proof" | "registry") => {
            command.env("YORI_TEST_PANEL", concat!(env!("CARGO_MANIFEST_DIR"), "/../app/tests/fixtures"));
        }
        Some("github" | "disabled" | "portable" | "portable-proof" | "portable-lifecycle") => {}
        _ => bail!("choose fixture, proof, registry, portable, portable-proof, portable-lifecycle, disabled or github"),
    }
    ensure!(
        cfg!(target_os = "macos") || env::var_os("DISPLAY").is_some() || env::var_os("WAYLAND_DISPLAY").is_some(),
        "select a private display or run just panel-demo for the headless demo"
    );
    let root = Path::new("/tmp").join(format!("yori-panel-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root)?;
    let result = run(command, &root, mode.as_deref());
    fs::remove_dir_all(&root)?;
    result
}

fn run(mut command: Command, root: &Path, mode: Option<&str>) -> Result<()> {
    scratch_environment(&mut command, root);
    match mode {
        Some("portable") => return portable(command, root, "approved", None),
        Some("portable-proof") => return portable(command, root, "approved", Some(proof::portable)),
        Some("portable-lifecycle") => return portable(command, root, "listed", Some(proof::lifecycle::run)),
        _ => (),
    }
    if mode == Some("disabled") {
        return verify_disabled(command, root);
    }
    if mode == Some("registry") {
        command.env("YORI_TEST_PANEL", root);
        proof::registry::assets(root)?;
        exercise(&mut command, root, Some(proof::registry::run), Launch::Panel)?;
        return exercise(&mut command, root, Some(proof::registry::restart), Launch::Panel);
    }
    let verify = mode == Some("proof");
    exercise(&mut command, root, verify.then_some(proof::run as Proof), Launch::Panel)?;
    if verify {
        exercise(&mut command, root, Some(proof::restart), Launch::Panel)?;
    }
    Ok(())
}

fn scratch_environment(command: &mut Command, root: &Path) {
    for key in ["DISPLAY", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR", "XAUTHORITY"] {
        if let Some(value) = env::var_os(key) {
            command.env(key, value);
        }
    }
    let app_home = root.join("app");
    command
        .current_dir(root)
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "C.UTF-8")
        .env("HOME", root)
        .env("YORI_HOME", root.join("home"))
        .env("YORI_APP_HOME", &app_home)
        .env("YORI_CONFIG_HOME", root.join("config"))
        .env("YORI_REMOTE_ONLY", "1")
        .env("YORI_BIN", root.join("no-daemon"))
        .env("YORI_APP_YORI", root.join("no-daemon"));
}

fn verify_disabled(mut command: Command, root: &Path) -> Result<()> {
    fs::create_dir(root.join("config"))?;
    fs::write(root.join("config/keys.toml"), "[app]\ncmd-shift-j = 'panel.open'\ncmd-shift-y = 'extensions.open'\n")?;
    command.env("YORI_TEST_PANEL", root);
    exercise(&mut command, root, Some(disabled), Launch::Default)
}

fn portable(mut command: Command, root: &Path, step: &str, verify: Option<Proof>) -> Result<()> {
    let folder = env::var_os("YORI_TEST_PANEL").ok_or_else(|| anyhow::anyhow!("missing portable fixture"))?;
    // A proof may damage its input, so it gets a copy.
    let copied = Command::new("cp").arg("-R").arg(folder).arg(root.join(FIXTURE)).status()?;
    ensure!(copied.success(), "cannot copy the portable fixture");
    let folder = root.join(FIXTURE);
    let app = root.join("app");
    fs::DirBuilder::new().mode(0o700).create(&app)?;
    answer(&folder, step, root)?;
    command.env("YORI_TEST_PANEL", folder);
    exercise(&mut command, root, verify, Launch::Discover)
}

/// Have the public directory give one of a portable fixture's answers.
fn answer(folder: &Path, step: &str, root: &Path) -> Result<()> {
    for (file, answer) in [("approvals.json", "test-response.json"), ("catalog.json", "test-catalog.json")] {
        fs::copy(folder.join(step).join(file), root.join("app").join(answer))?;
    }
    Ok(())
}

const FIXTURE: &str = "portable-fixture";

enum Launch {
    Default,
    Panel,
    Discover,
}
type Proof = fn(&AppSocket, u32, &Path) -> Result<()>;
fn exercise(command: &mut Command, root: &Path, verify: Option<Proof>, launch: Launch) -> Result<()> {
    let mut child = command.spawn()?;
    if let Err(error) = walkthrough(&mut child, root, verify, launch) {
        if child.try_wait()?.is_none() {
            child.kill()?;
            child.wait()?;
        }
        return Err(error);
    }
    if verify.is_none() {
        println!("Choose Review release. Close the window to discard the scratch session.");
    }
    let status = child.wait()?;
    ensure!(status.success(), "the demo ended with {status}");
    Ok(())
}

fn walkthrough(child: &mut Child, root: &Path, verify: Option<Proof>, launch: Launch) -> Result<()> {
    let socket = AppSocket::in_app_home(&root.join("app"));
    open(child, &socket)?;
    match launch {
        Launch::Panel => {
            socket.run("panel.open", &[])?;
        }
        Launch::Discover => {
            socket.run("extensions.open", &[])?;
        }
        Launch::Default => (),
    }
    if let Some(test) = verify {
        test(&socket, child.id(), root)?;
        socket.quit()?;
    }
    Ok(())
}

fn open(child: &mut Child, socket: &AppSocket) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !socket.answers() {
        if let Some(status) = child.try_wait()? {
            bail!("the demo exited during launch with {status}");
        }
        ensure!(Instant::now() < deadline, "the demo window did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

fn disabled(app: &AppSocket, _: u32, root: &Path) -> Result<()> {
    for id in ["panel.open", "extensions.open"] {
        ensure!(
            app.state()?["problems"].to_string().contains(&format!("no command called `{id}`")),
            "shortcut {id} accepted"
        );
        ensure!(app.run(id, &[]).is_err(), "{id} available");
    }
    for chord in ["cmd-shift-j", "cmd-shift-y"] {
        app.key(chord)?;
        let view = app.state()?;
        ensure!(yori_automation::state::labels(&view).contains(&"Add a machine"));
        ensure!(!yori_automation::state::labels(&view).contains(&"Extensions"));
    }
    for folder in ["fixture-approvals", "panel-approvals"] {
        ensure!(!root.join("app").join(folder).exists());
    }
    Ok(())
}
