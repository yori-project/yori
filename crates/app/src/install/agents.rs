//! Updating installed agents' global instructions on `just install` so they
//! know about Yori's Agent Kit (`yori open`/`yori diff`), helper shells
//! (`yori run`), embedded browser (`yori-browser` MCP) and layout tools inside
//! a Yori terminal.
//!
//! Reads the shipped catalog (`model::catalog::SHIPPED`) for agent instruction
//! file locations so no program names live in code. Only agents whose config
//! directory already exists on disk are touched; everything outside the
//! `<!-- yori-tools:begin -->` / `<!-- yori-tools:end -->` (and legacy
//! `<!-- yori-helpers:begin -->` / `<!-- yori-helpers:end -->`) markers is kept
//! intact, as are the file's permissions and a link to it; a file whose
//! markers don't pair up is refused, since what is ours in it can't be told
//! from what is the person's.

use super::at;
use super::into_place::write_into_place;
use crate::model::catalog::{SHIPPED, agent_instructions};
use std::ffi::OsString;
use std::io;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

pub(super) const NEW_FILE_MODE: u32 = 0o644;
/// The part of a file's mode that isn't its type.
#[cfg(unix)]
const PERMISSION_BITS: u32 = 0o7777;

/// Start marker for Yori's agent tools instructions block.
pub const BEGIN: &str = "<!-- yori-tools:begin -->";
/// End marker for Yori's agent tools instructions block.
pub const END: &str = "<!-- yori-tools:end -->";
const OLD_BEGIN: &str = "<!-- yori-helpers:begin -->";
const OLD_END: &str = "<!-- yori-helpers:end -->";

const BODY: &str = "\
Inside a Yori terminal (`YORI_TERMINAL_TOKEN` set), use Yori's built-in tools:
- Ask listening apps to show a file with `yori open path:line` (or `yori` MCP `open_file`)
  or show Changes with `yori diff [path]` (or `open_changes`). Delivery does not confirm display.
- Start long-running background commands as helper shells with `yori run --name <name> -- command args`.
  Use its address with `yori read <terminal>` for its screen and `yori wait <terminal>` for its turn.
- Prefer the `yori-browser` MCP server (Yori's embedded browser pane) over external browser MCP
  servers or extensions when opening, previewing, or inspecting web pages. If `yori-browser`
  tools are unavailable, run `yori browser open [url|port]`.
- To inspect, create, validate, or switch Yori window layouts, use `yori layout list|guide|check|switch`
  (or `yori` MCP `list_layouts`, `layout_guide`, `check_layout`, `switch_layout`). Read `guide-1.md`
  and `layout-schema-1.json` in the layouts folder before writing `<name>/layout.json`; Yori
  hot-reloads valid layouts immediately and built-in names are read-only.";

/// Updates every catalog agent whose configuration directory already exists
/// under `home` (or its environment override from `var`), returning the display
/// names of the agents updated.
pub fn update_known_agents(home: &Path, var: impl Fn(&str) -> Option<OsString>) -> io::Result<Vec<String>> {
    let entries = agent_instructions(SHIPPED).map_err(io::Error::other)?;
    let mut updated = Vec::new();
    for (name, inst) in entries {
        let Some(dir) = resolve_config_dir(home, &inst.dir, inst.env.as_deref(), &var) else { continue };
        if !dir.is_dir() {
            continue;
        }
        update_file(&dir.join(&inst.file))?;
        updated.push(name);
    }
    Ok(updated)
}

fn update_file(path: &Path) -> io::Result<()> {
    if path.symlink_metadata().is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        return write_into_place(path, with_section("").map_err(io::Error::other)?.as_bytes(), NEW_FILE_MODE);
    }
    // The file a link leads to, so the rename never replaces the link.
    let real = std::fs::canonicalize(path).map_err(at("finding", path))?;
    let existing = std::fs::read_to_string(&real).map_err(at("reading", path))?;
    let next = with_section(&existing).map_err(io::Error::other).map_err(at("updating", path))?;
    if next == existing {
        return Ok(());
    }
    let mode = existing_file_mode(&real, path)?;
    write_into_place(&real, next.as_bytes(), mode)
}

pub(super) fn existing_file_mode(real: &Path, display: &Path) -> io::Result<u32> {
    #[cfg(unix)]
    {
        Ok(real.metadata().map_err(at("reading", display))?.permissions().mode() & PERMISSION_BITS)
    }
    #[cfg(not(unix))]
    {
        let _ = (real, display);
        Ok(NEW_FILE_MODE)
    }
}

pub(super) fn resolve_config_dir(
    home: &Path,
    default_dir: &str,
    env_override: Option<&str>,
    var: &impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    if let Some(env_name) = env_override
        && let Some(val) = var(env_name).filter(|v| !v.is_empty())
    {
        let path = PathBuf::from(val);
        if path.is_absolute() {
            return Some(path);
        }
    }
    default_dir.strip_prefix("~/").map(|rel| home.join(rel))
}

/// Replaces any existing Yori tools section in `existing`, or appends it
/// cleanly while preserving all other content. Refuses markers that don't pair
/// up.
pub fn with_section(existing: &str) -> Result<String, String> {
    let stripped = without_section(existing)?;
    let trimmed = stripped.trim_end_matches('\n');
    let gap = if trimmed.is_empty() { "" } else { "\n\n" };
    Ok(format!("{trimmed}{gap}{BEGIN}\n{BODY}\n{END}\n"))
}

fn marker_end(line: &str) -> Result<Option<&'static str>, String> {
    match line.trim_end_matches(['\r', '\n']) {
        BEGIN => Ok(Some(END)),
        OLD_BEGIN => Ok(Some(OLD_END)),
        END | OLD_END => Err(unpaired()),
        _ => Ok(None),
    }
}

fn without_section(text: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut closing: Option<&'static str> = None;
    for line in text.split_inclusive('\n') {
        if let Some(end) = closing {
            if line.trim_end_matches(['\r', '\n']) == end {
                closing = None;
            } else if marker_end(line)?.is_some() {
                return Err(unpaired());
            }
            continue;
        }
        match marker_end(line)? {
            Some(end) => closing = Some(end),
            None => out.push_str(line),
        }
    }
    if closing.is_some() { Err(unpaired()) } else { Ok(out) }
}

fn unpaired() -> String {
    format!("its {BEGIN} and {END} lines don't pair up; fix or remove them, then install again")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_section_appends_replaces_and_migrates_legacy_markers() {
        let first = with_section("# My rules\nKeep it simple.\n").unwrap();
        assert!(first.starts_with("# My rules\nKeep it simple.\n\n<!-- yori-tools:begin -->\n"));
        assert!(first.ends_with("<!-- yori-tools:end -->\n"));

        let second = with_section(&first).unwrap();
        assert_eq!(first, second);
        assert_eq!(second.matches(BEGIN).count(), 1);

        let legacy = "# My rules\n\n<!-- yori-helpers:begin -->\nold\n<!-- yori-helpers:end -->\n";
        let migrated = with_section(legacy).unwrap();
        assert!(migrated.contains(BEGIN) && !migrated.contains(OLD_BEGIN));
        assert_eq!(migrated.matches(BEGIN).count(), 1);
    }

    #[test]
    fn update_known_agents_touches_only_existing_dirs_and_honors_env() {
        let home = std::env::temp_dir().join(format!("yori-agents-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".gemini/config")).unwrap();
        std::fs::write(home.join(".gemini/config/AGENTS.md"), "# Existing\n").unwrap();

        let custom_dir = home.join("custom-agent-dir");
        std::fs::create_dir_all(&custom_dir).unwrap();

        let updated = update_known_agents(&home, |name| {
            (name == "CLAUDE_CONFIG_DIR").then(|| custom_dir.as_os_str().to_os_string())
        })
        .unwrap();

        assert!(updated.iter().any(|n| n == "Antigravity"), "{updated:?}");
        assert!(updated.iter().any(|n| n == "Claude Code"), "{updated:?}");
        assert!(!updated.iter().any(|n| n == "Codex"), "missing dir must not be created: {updated:?}");
        assert!(!home.join(".codex").exists());

        let agy = std::fs::read_to_string(home.join(".gemini/config/AGENTS.md")).unwrap();
        assert!(agy.contains("# Existing"));
        assert!(agy.contains("yori run --name"));
        assert!(agy.contains("yori-browser"));
        assert!(agy.contains("yori layout list|guide|check|switch"));

        let custom = std::fs::read_to_string(custom_dir.join("CLAUDE.md")).unwrap();
        assert!(custom.contains(BEGIN));
        let _ = std::fs::remove_dir_all(&home);
    }

    /// A home whose one agent folder, `.codex`, is there.
    fn home_with_codex(name: &str) -> (PathBuf, PathBuf) {
        let home = std::env::temp_dir().join(format!("yori-agents-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".codex")).unwrap();
        let file = home.join(".codex/AGENTS.md");
        (home, file)
    }

    #[test]
    fn a_file_with_damaged_markers_is_left_as_it_is_and_named() {
        let damaged = [
            format!("# Mine\n{BEGIN}\nrules after a lost end\n"),
            format!("# Mine\n{END}\nrules\n"),
            format!("{BEGIN}\nrules\n{BEGIN}\nold\n{END}\n"),
            format!("{END}\nrules\n{BEGIN}\n"),
        ];
        let (home, file) = home_with_codex("damaged");
        for text in damaged {
            std::fs::write(&file, &text).unwrap();
            let why = update_known_agents(&home, |_| None).unwrap_err().to_string();
            assert!(why.contains(".codex/AGENTS.md"), "{why}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn line_endings_outside_the_section_are_kept() {
        let (home, file) = home_with_codex("crlf");
        std::fs::write(&file, "# Mine\r\nrule\r\n").unwrap();
        update_known_agents(&home, |_| None).unwrap();
        let first = std::fs::read_to_string(&file).unwrap();
        assert!(first.starts_with("# Mine\r\nrule\r\n"), "{first:?}");
        update_known_agents(&home, |_| None).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), first);
        // The markers are found with either line ending.
        std::fs::write(&file, first.replace("\r\n", "\n").replace('\n', "\r\n")).unwrap();
        update_known_agents(&home, |_| None).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap().matches(BEGIN).count(), 1);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_linked_file_is_written_where_it_leads_and_keeps_its_mode() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        let (home, file) = home_with_codex("linked");
        let real = home.join("dotfiles-AGENTS.md");
        std::fs::write(&real, "# Mine\n").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&real, &file).unwrap();
        update_known_agents(&home, |_| None).unwrap();
        assert!(file.symlink_metadata().unwrap().is_symlink());
        assert!(std::fs::read_to_string(&real).unwrap().contains(BEGIN));
        assert_eq!(real.metadata().unwrap().permissions().mode() & 0o7777, 0o600);
        // A link that leads nowhere isn't replaced.
        std::fs::remove_file(&real).unwrap();
        assert!(update_known_agents(&home, |_| None).is_err());
        assert!(file.symlink_metadata().unwrap().is_symlink());
        let _ = std::fs::remove_dir_all(&home);
    }
}
