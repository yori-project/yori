//! Prepare a joint release in a clean desktop checkout. Never push or tag.
mod versions;

use anyhow::{Context, Result, ensure};
use std::fs;
use std::path::Path;
use std::process::{self, Command};
use toml_edit::{DocumentMut, value};
use versions::Change;

fn main() -> Result<()> {
    let [_, next] = std::env::args()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| anyhow::anyhow!("usage: just prepare-release X.Y.Z"))?;
    let head = clean_head()?;
    let stage = Path::new("target").join(format!("release-prep-{}", process::id()));
    fs::create_dir_all("target")?;
    fs::create_dir(&stage)?;
    let result = prepare(&stage, &next, &head);
    fs::remove_dir_all(&stage).context("removing temporary checkout")?;
    result?;
    println!("Prepared {next}. Review git diff -- Cargo.toml Cargo.lock before committing.");
    Ok(())
}

fn prepare(stage: &Path, next: &str, head: &str) -> Result<()> {
    run(Command::new("git").args(["checkout-index", "--all"]).arg(format!("--prefix={}/", stage.display())))?;
    let manifest_path = stage.join("Cargo.toml");
    let lock_path = stage.join("Cargo.lock");
    let mut manifest = read(&manifest_path)?;
    let mut lock = read(&lock_path)?;
    let current = manifest["workspace"]["package"]["version"].as_str().context("missing workspace version")?.to_owned();
    let change = Change::new(&current, next)?;
    manifest["workspace"]["package"]["version"] = value(next);
    fs::write(&manifest_path, manifest.to_string())?;

    let mut update = Command::new("cargo");
    update.current_dir(stage).arg("update");
    for name in change.registry_names(&lock)? {
        update.args(["--package", name]);
    }
    run(&mut update)?;
    change.apply(&mut lock, &read(&lock_path)?)?;
    fs::write(&lock_path, lock.to_string())?;
    run(Command::new("cargo").current_dir(stage).args(["fetch", "--locked"]))?;
    ensure!(clean_head()? == head, "checkout changed during preparation");
    fs::rename(manifest_path, "Cargo.toml")?;
    fs::rename(lock_path, "Cargo.lock").context("only Cargo.toml changed, check git diff")?;
    Ok(())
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
