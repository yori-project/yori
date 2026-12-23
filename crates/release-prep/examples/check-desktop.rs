//! Verify the standalone executable before it enters an archive or package.
//! All desktop jobs build on the architecture that will run the app.
use anyhow::{Context, Result, ensure};
use std::{env, fs, path::Path};

const MAC: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));
const LINUX: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));

fn main() -> Result<()> {
    let path = env::args_os().nth(1).context("expected a desktop binary")?;
    let app = fs::read(&path).with_context(|| format!("reading {path:?}"))?;
    let root = Path::new("crates/app/panels");
    let signed = root.join("distribution");
    check(&app, &signed.join("approval-key.json"), MAC || LINUX)?;
    check(&app, &signed.join("panel-runner"), MAC)?;
    check(&app, &signed.join("yori-isolation-probe"), MAC)?;
    if LINUX {
        check(&app, &root.join("portable/target/x86_64-unknown-linux-musl/release/panel-runner"), true)?;
    }
    Ok(())
}

fn check(app: &[u8], path: &Path, expected: bool) -> Result<()> {
    let input = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    ensure!(!input.is_empty(), "empty {}", path.display());
    let embedded = app.windows(input.len()).any(|window| window == input);
    ensure!(embedded == expected, "{} embedded = {embedded}, expected {expected}", path.display());
    Ok(())
}
