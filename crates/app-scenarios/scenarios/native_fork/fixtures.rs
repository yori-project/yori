use anyhow::{Context as _, Result, ensure};
use std::path::{Path, PathBuf};
use yori_scenario::{Machine, PROCESS_TIMEOUT, World};

pub(super) async fn compile(world: &World) -> Result<PathBuf> {
    let run = world.root().file_name().context("scenario root has no name")?;
    let folder = yori_scenario::target_dir().join("native-fork-fixtures").join(run);
    std::fs::create_dir_all(&folder)?;
    let shell = folder.join("bash");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("scenarios/native_fork/fixture/main.rs");
    let mut compiler = tokio::process::Command::new("clippy-driver");
    compiler.args(["--edition=2024", "--deny=warnings", "--crate-name=app_native_fork_fixture"]);
    compiler.arg(source).arg("-o").arg(&shell).kill_on_drop(true);
    let output = tokio::time::timeout(PROCESS_TIMEOUT, compiler.output()).await??;
    ensure!(output.status.success(), "fixture compilation failed: {}", String::from_utf8_lossy(&output.stderr));
    Ok(shell)
}

pub(super) fn install(machine: &Machine, executable: &Path) -> Result<()> {
    for name in ["codex", "claude"] {
        let target = machine.home().join(".bin").join(name);
        ensure!(!target.exists(), "fixture would overwrite an existing program");
        std::fs::copy(executable, &target)?;
        ensure!(std::fs::read(executable)? == std::fs::read(target)?, "fixture copy differs");
    }
    Ok(())
}

pub(super) fn preflight(machine: &Machine, executable: &Path) -> Result<()> {
    let expected = std::fs::read(executable)?;
    for name in ["codex", "claude"] {
        let path = machine.home().join(".bin").join(name);
        let metadata = std::fs::symlink_metadata(&path)?;
        ensure!(metadata.file_type().is_file(), "fixture is not a regular non-symlink file");
        ensure!(executable_permissions(&metadata), "fixture is not executable");
        ensure!(std::fs::read(path)? == expected, "fixture differs from the reviewed compiled binary");
    }
    Ok(())
}

#[cfg(unix)]
fn executable_permissions(metadata: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn executable_permissions(_: &std::fs::Metadata) -> bool {
    false
}

pub(super) fn source_folder(machine: &Machine, session: &str) -> Result<PathBuf> {
    let folder = machine.home().join("folders").join(session);
    std::fs::create_dir_all(&folder)?;
    Ok(folder.canonicalize()?)
}

pub(super) fn source_proof(machine: &Machine, name: &str, folder: &Path, expected: &Path) -> Result<Proof> {
    let proof = proof(folder, "source")?;
    ensure!(proof.folder == expected, "source did not run in its own explicit folder");
    check_source(machine, name, &proof)?;
    ensure!(!proof.folder.join("capture-proof").exists(), "ordinary startup masqueraded as login capture");
    Ok(proof)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Proof {
    pub(super) pid: u32,
    pub(super) folder: PathBuf,
    pub(super) executable: PathBuf,
}

pub(super) fn proof(folder: &Path, role: &str) -> Result<Proof> {
    let text = std::fs::read_to_string(folder.join(format!("{role}-proof")))?;
    let mut lines = text.lines();
    let pid = lines.next().context("fixture pid missing")?.parse()?;
    let folder = lines.next().context("fixture folder missing")?.into();
    let executable = lines.next().context("fixture executable missing")?.into();
    ensure!(lines.next().is_none(), "unexpected fixture proof field");
    Ok(Proof { pid, folder, executable })
}

pub(super) fn check_pair(machine: &Machine, name: &str, before: &Proof) -> Result<()> {
    let folder = &before.folder;
    let source = proof(folder, "source")?;
    let child = proof(folder, "child")?;
    ensure!(&source == before, "source process proof changed");
    ensure!(source.pid != child.pid, "fork reused the source process");
    ensure!(source.folder == child.folder, "fork left the source folder");
    check_source(machine, name, &source)?;
    check_source(machine, name, &child)?;
    ensure!(std::fs::read_to_string(folder.join("capture-proof"))? == "exact login payload\n", "capture absent");
    Ok(())
}

pub(super) fn check_source(machine: &Machine, name: &str, proof: &Proof) -> Result<()> {
    let executable = machine.home().join(".bin").join(name).canonicalize()?;
    ensure!(proof.executable == executable, "not the selected native fixture");
    ensure!(std::fs::read_link(format!("/proc/{}/exe", proof.pid))? == executable, "native process changed or ended");
    Ok(())
}
