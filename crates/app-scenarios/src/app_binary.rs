//! The `yori-app` app people run: the one the runner built
//! from this workspace (with `harness`, its test catalog), or the one
//! `YORI_APP_BIN` names.

use anyhow::{Result, bail};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tokio::sync::OnceCell;
use yori_scenario::Scenario;

/// Set this to run app people on a particular `yori-app` binary.
pub const YORI_APP_BIN: &str = "YORI_APP_BIN";

/// The app the runner built, which beats every other place.
static BUILT_APP: OnceLock<PathBuf> = OnceLock::new();

/// Whether app people run in the selected scenarios: one
/// tagged `app` isn't waiting for a task, which would open no app.
pub fn app_needed(scenarios: &[&'static Scenario]) -> bool {
    let waits = |s: &Scenario| {
        crate::WAITING.tasks_of(s.id).is_some_and(|tasks| tasks.iter().any(|t| crate::WAITING.unbuilt(t).is_some()))
    };
    scenarios.iter().any(|s| s.tags.contains(&"app") && !waits(s))
}

/// Build the app from this workspace as the core builds a program
/// (`cargo build --workspace --bin yori-app`, with the `harness` feature the
/// workspace build gives it): exactly the binary cargo says it built.
pub fn build_app() -> Result<PathBuf> {
    yori_scenario::runner::build_program(&workspace(), "yori-app", &["yori-app/harness"], YORI_APP_BIN)
}

/// Run app people on this `yori-app` from now on in this process. The
/// first call wins; call it before any app opens.
pub fn use_app(bin: PathBuf) {
    let _ = BUILT_APP.set(bin);
}

/// The `yori-app` binary app people run: the one the runner built,
/// `$YORI_APP_BIN`, or the one built alongside this harness, built with
/// [`build_app`] if it isn't there yet. Found once per process.
pub async fn app_binary() -> Result<PathBuf> {
    static FOUND: OnceCell<std::result::Result<PathBuf, String>> = OnceCell::const_new();
    let found = FOUND.get_or_init(|| async { find_or_build_app().await.map_err(|e| format!("{e:#}")) }).await;
    match found {
        Ok(p) => Ok(p.clone()),
        Err(e) => bail!("{e}"),
    }
}

/// The workspace root: this crate is `crates/app-scenarios` in it.
pub(crate) fn workspace() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().and_then(Path::parent).unwrap_or(manifest).to_path_buf()
}

async fn find_or_build_app() -> Result<PathBuf> {
    if let Some(bin) = BUILT_APP.get() {
        return Ok(bin.clone());
    }
    if let Some(bin) = std::env::var_os(YORI_APP_BIN) {
        let bin = PathBuf::from(bin);
        if !bin.is_file() {
            bail!("{YORI_APP_BIN} is {}, which isn't a file", bin.display());
        }
        return Ok(bin);
    }
    if let Some(bin) = yori_scenario::built_alongside("yori-app").into_iter().find(|p| p.is_file()) {
        return Ok(bin);
    }
    tokio::task::spawn_blocking(build_app).await?
}
