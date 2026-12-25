//! A stand-in for a catalog agent that takes a first prompt on its command
//! line: it shows each argument it was started with, bracketed, so one split,
//! merged or added shows, then echoes what it hears.

use anyhow::{Context as _, Result};
use std::path::{Path, PathBuf};
use yori_scenario::{Machine, write_executable};

/// Its id, name and program in the test catalog (`app::TEST_CATALOG`): no
/// longer than the 15 bytes Linux keeps of a program's name.
pub const PROMPTED_AGENT: &str = "yori-told-agent";

const SCRIPT: &str = r#"trap 'echo "prompted agent ended"; exit 130' INT
for a; do printf '[%s]\n' "$a"; done
echo "prompted agent ready"
while read -r line; do echo "prompted agent heard: $line"; done
"#;

/// Put it on `machine`'s `PATH`, beside the harness's own stand-ins.
pub fn has_the_prompted_agent(machine: &Machine) -> Result<()> {
    let programs = machine.home().join(".bin");
    let script = format!("#!{}\n{SCRIPT}", shell_in(&programs)?.display());
    write_executable(&programs.join(PROMPTED_AGENT), script.as_bytes())
}

/// The shell its script runs in. macOS names a script by its interpreter, so
/// there it is a link to `/bin/sh` that has the agent's name.
fn shell_in(programs: &Path) -> Result<PathBuf> {
    let system = PathBuf::from("/bin/sh");
    if !cfg!(target_os = "macos") {
        return Ok(system);
    }
    let shells = programs.join(".sh");
    std::fs::create_dir_all(&shells).with_context(|| format!("making {}", shells.display()))?;
    let shell = shells.join(PROMPTED_AGENT);
    std::os::unix::fs::symlink(&system, &shell).with_context(|| format!("linking {}", shell.display()))?;
    Ok(shell)
}
