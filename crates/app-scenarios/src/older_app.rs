//! The app as it was before it saved its windows in `window-state.json`: a
//! published release's, fetched and checked as every release is
//! (`crate::releases`), and unpacked from what a person installs.

use crate::releases::daemon_release;
use anyhow::{Context as _, Result, anyhow, bail};
use std::path::{Path, PathBuf};
use std::process::Command;
use yori_release::Which;

/// The last release whose app knows only `layout.json`.
const BEFORE_WINDOW_STATE: &str = "0.2.1";

/// That release's app, unpacked in `into`: its program.
pub(crate) async fn unpacked(into: PathBuf) -> Result<PathBuf> {
    tokio::task::spawn_blocking(move || fetch_and_unpack(&into)).await?
}

fn fetch_and_unpack(into: &Path) -> Result<PathBuf> {
    let package = package()?;
    let fetched = daemon_release().fetched(&Which::Version(BEFORE_WINDOW_STATE.into()), vec![package.into()])?;
    let file = fetched.file(package).ok_or_else(|| anyhow!("the fetcher kept no {package}"))?;
    // Unpacked anew each time: only the package is checked, not what a run
    // before this one left of it.
    std::fs::create_dir_all(into).with_context(|| format!("making {}", into.display()))?;
    let program = if cfg!(target_os = "macos") {
        run(Command::new("ditto").args(["-x", "-k"]).arg(file).arg(into))?;
        into.join("Yori.app/Contents/MacOS/yori-app")
    } else {
        run(Command::new("ar").arg("x").arg(file).arg("data.tar.xz").current_dir(into))?;
        run(Command::new("tar").args(["-xJf", "data.tar.xz", "./usr/bin/yori-app"]).current_dir(into))?;
        into.join("usr/bin/yori-app")
    };
    if !program.is_file() {
        bail!("{package} of {BEFORE_WINDOW_STATE} holds no {}", program.display());
    }
    Ok(program)
}

/// The package of the app a person on this system installs.
fn package() -> Result<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Ok("Yori-linux-amd64.deb"),
        ("linux", "aarch64") => Ok("Yori-linux-arm64.deb"),
        ("macos", "aarch64") => Ok("Yori-macos-aarch64.zip"),
        (os, arch) => bail!("{BEFORE_WINDOW_STATE} has no app for {os} on {arch}"),
    }
}

fn run(command: &mut Command) -> Result<()> {
    let done = command.output().with_context(|| format!("running {command:?}"))?;
    if !done.status.success() {
        bail!("{command:?} failed: {}", String::from_utf8_lossy(&done.stderr));
    }
    Ok(())
}
