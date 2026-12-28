//! Prepare a joint release in a clean desktop checkout. Never push or tag.
mod snapshot;
mod versions;

use anyhow::{Context, Result, ensure};
use std::fs;
use std::path::Path;
use std::process::{self, Command};
use toml_edit::{DocumentMut, value};
use versions::Change;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (next, inputs) = match args.as_slice() {
        [action, source, out] if action == "snapshot" => {
            return snapshot::export(Path::new(source), Path::new(out));
        }
        [next] => (next, None),
        [next, packages] => (next, Some(Path::new(packages))),
        _ => anyhow::bail!("usage: just prepare-release X.Y.Z [PACKAGES]"),
    };
    let head = clean_head()?;
    let stage = Path::new("target").join(format!("release-prep-{}", process::id()));
    fs::create_dir_all("target")?;
    fs::create_dir(&stage)?;
    let result = prepare(&stage, next, &head, inputs);
    fs::remove_dir_all(&stage).context("removing temporary checkout")?;
    result?;
    println!("Prepared {next}. Review git diff -- Cargo.toml Cargo.lock before committing.");
    Ok(())
}

fn prepare(stage: &Path, next: &str, head: &str, inputs: Option<&Path>) -> Result<()> {
    run(Command::new("git").args(["checkout-index", "--all"]).arg(format!("--prefix={}/", stage.display())))?;
    let manifest_path = stage.join("Cargo.toml");
    let lock_path = stage.join("Cargo.lock");
    let mut manifest = read(&manifest_path)?;
    let mut lock = read(&lock_path)?;
    update_lock(stage, next, inputs, &mut manifest, &mut lock)?;
    ensure!(clean_head()? == head, "checkout changed during preparation");
    fs::rename(manifest_path, "Cargo.toml")?;
    fs::rename(lock_path, "Cargo.lock").context("only Cargo.toml changed, check git diff")?;
    Ok(())
}

fn update_lock(
    stage: &Path,
    next: &str,
    inputs: Option<&Path>,
    manifest: &mut DocumentMut,
    lock: &mut DocumentMut,
) -> Result<()> {
    let current = workspace_version(manifest)?.to_owned();
    let change = Change::new(&current, next)?;
    raise_manifest(manifest, lock, &change, next)?;
    let mut fetch = Command::new("cargo");
    fetch.current_dir(stage).args(["fetch", "--locked"]);
    if let Some(source) = inputs {
        stage_packages(&mut fetch, source, lock, &change, next)?;
    }
    fs::write(stage.join("Cargo.toml"), manifest.to_string())?;
    if inputs.is_none() {
        resolve(stage, &change, lock)?;
    }
    fs::write(stage.join("Cargo.lock"), lock.to_string())?;
    run(&mut fetch)
}

/// Make `manifest` the next release's. Before `lock` is: its crates are
/// known by the current version.
fn raise_manifest(manifest: &mut DocumentMut, lock: &DocumentMut, change: &Change<'_>, next: &str) -> Result<()> {
    manifest["workspace"]["package"]["version"] = value(next);
    change.raise_requirements(manifest, &change.registry_names(lock)?)
}

fn workspace_version(manifest: &DocumentMut) -> Result<&str> {
    manifest["workspace"]["package"]["version"].as_str().context("missing workspace version")
}

fn stage_packages(
    fetch: &mut Command,
    source: &Path,
    lock: &mut DocumentMut,
    change: &Change<'_>,
    next: &str,
) -> Result<()> {
    let home = fetch.get_current_dir().context("missing staging directory")?.canonicalize()?.join("cargo-home");
    fetch.env("CARGO_HOME", &home);
    run(fetch)?;
    snapshot::prepare(source, &home, lock, change, next)?;
    fetch.arg("--offline");
    Ok(())
}

fn resolve(stage: &Path, change: &Change<'_>, lock: &mut DocumentMut) -> Result<()> {
    let mut update = Command::new("cargo");
    update.current_dir(stage).arg("update");
    for name in change.registry_names(lock)? {
        update.args(["--package", name]);
    }
    run(&mut update)?;
    change.apply(lock, &read(&stage.join("Cargo.lock"))?)
}

fn read(path: &Path) -> Result<DocumentMut> {
    fs::read_to_string(path)?.parse().with_context(|| format!("reading {}", path.display()))
}

fn clean_head() -> Result<String> {
    run(Command::new("git").args(["diff", "--quiet", "HEAD", "--"])).context("use a clean release checkout")?;
    run(Command::new("git").args(["diff", "--cached", "--quiet", "HEAD", "--"]))?;
    let head = Command::new("git").args(["rev-parse", "HEAD"]).output()?;
    ensure!(head.status.success(), "unable to read HEAD");
    Ok(String::from_utf8(head.stdout)?)
}

fn run(command: &mut Command) -> Result<()> {
    let status = command.status()?;
    ensure!(status.success(), "{command:?} failed with {status}");
    Ok(())
}
