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
        Some("github" | "disabled") => {}
        _ => bail!("choose fixture, proof, registry, disabled or github"),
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
    if mode == Some("disabled") {
        fs::create_dir(root.join("config"))?;
        fs::write(
            root.join("config/keys.toml"),
            "[app]\ncmd-shift-j = 'panel.open'\ncmd-shift-y = 'extensions.open'\n",
        )?;
        command.env("YORI_TEST_PANEL", root);
        return exercise(&mut command, root, Some(disabled), Launch::Default);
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

enum Launch {
    Default,
    Panel,
}
type Proof = fn(&AppSocket, u32, &Path) -> Result<()>;
fn exercise(command: &mut Command, root: &Path, verify: Option<Proof>, launch: Launch) -> Result<()> {
    let mut child = command.spawn()?;
    let app_home = root.join("app");
    let socket = AppSocket::in_app_home(&app_home);
    let result = open(&mut child, &socket).and_then(|()| {
        if matches!(launch, Launch::Panel) {
            socket.run("panel.open", &[])?;
        }
        if let Some(test) = verify {
            test(&socket, child.id(), root)?;
            socket.quit()?;
        }
        Ok(())
    });
    if let Err(error) = result {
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
