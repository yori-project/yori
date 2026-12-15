//! Global user instructions and JSON settings defaults metadata for catalog
//! agents, used by `just install` to configure installed agents.

use super::super::Kind;
use serde::Deserialize;

/// Where an agent keeps its global user instructions file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instructions {
    /// Default config directory starting with `~/`.
    pub dir: String,
    /// Optional environment variable that overrides `dir` when set.
    pub env: Option<String>,
    /// Instructions filename inside `dir` (no path separators).
    pub file: String,
}

/// Default top-level JSON keys to add to an agent's global settings file when
/// absent.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentSettings {
    /// Default config directory starting with `~/`.
    pub dir: String,
    /// Optional environment variable that overrides `dir` when set.
    pub env: Option<String>,
    /// JSON settings filename inside `dir` (no path separators).
    pub file: String,
    /// Keys inserted into the top-level JSON object only when not already set.
    pub defaults: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Raw {
    dir: String,
    #[serde(default)]
    env: Option<String>,
    file: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawSettings {
    dir: String,
    #[serde(default)]
    env: Option<String>,
    file: String,
    defaults: serde_json::Map<String, serde_json::Value>,
}

struct Location<'a> {
    dir: &'a str,
    file: &'a str,
    env: Option<&'a str>,
}

/// Validates an optional `instructions` block from `catalog.toml`.
pub(super) fn checked(id: &str, kind: Kind, raw: Option<Raw>) -> Result<Option<Instructions>, String> {
    let Some(raw) = raw else { return Ok(None) };
    let loc = Location { dir: &raw.dir, file: &raw.file, env: raw.env.as_deref() };
    check_location(id, kind, "instructions", loc)?;
    Ok(Some(Instructions { dir: raw.dir, env: raw.env, file: raw.file }))
}

/// Validates an optional `settings` block from `catalog.toml`.
pub(super) fn checked_settings(
    id: &str,
    kind: Kind,
    raw: Option<RawSettings>,
) -> Result<Option<AgentSettings>, String> {
    let Some(raw) = raw else { return Ok(None) };
    let loc = Location { dir: &raw.dir, file: &raw.file, env: raw.env.as_deref() };
    check_location(id, kind, "settings", loc)?;
    if raw.defaults.is_empty() {
        return Err(format!("catalog entry {id}: settings.defaults must not be empty"));
    }
    Ok(Some(AgentSettings { dir: raw.dir, env: raw.env, file: raw.file, defaults: raw.defaults }))
}

fn check_location(id: &str, kind: Kind, section: &str, loc: Location<'_>) -> Result<(), String> {
    if kind != Kind::Agent {
        return Err(format!("catalog entry {id}: only agents may set {section}"));
    }
    if !valid_dir(loc.dir) {
        return Err(format!("catalog entry {id}: {section}.dir must start with ~/ without .."));
    }
    if !valid_file(loc.file) {
        return Err(format!("catalog entry {id}: {section}.file must be a plain filename"));
    }
    if !valid_env(loc.env) {
        return Err(format!("catalog entry {id}: {section}.env must be a valid variable name"));
    }
    Ok(())
}

fn valid_dir(dir: &str) -> bool {
    dir.starts_with("~/") && !dir.contains("..")
}

fn valid_file(file: &str) -> bool {
    !file.is_empty() && !file.contains('/') && !file.contains('\\') && file != ".."
}

fn valid_env(env: Option<&str>) -> bool {
    env.is_none_or(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
}

#[cfg(test)]
mod tests {
    use super::super::super::{SHIPPED, agent_settings, parse};

    fn entry_with_settings(kind: &str, settings: &str) -> String {
        format!(
            r##"
[[program]]
id = "sample"
name = "Sample"
kind = "{kind}"
match = ["sample"]
detect = "sample"
start = ["sample", "{{folder}}"]
mark = {{ letters = "S", background = "#112233", foreground = "#FFFFFF" }}
[program.settings]
{settings}
"##
        )
    }

    #[test]
    fn shipped_agent_settings_parse() {
        let shipped = agent_settings(SHIPPED).expect("shipped agent settings parse");
        assert!(!shipped.is_empty());
    }

    #[test]
    fn invalid_agent_settings_are_rejected() {
        let cases = [
            entry_with_settings("editor", "dir = \"~/.ed\"\nfile = \"settings.json\"\ndefaults = { a = 1 }"),
            entry_with_settings("agent", "dir = \"~/.ag\"\nfile = \"settings.json\"\ndefaults = {}"),
            entry_with_settings("agent", "dir = \"~/../etc\"\nfile = \"settings.json\"\ndefaults = { a = 1 }"),
            entry_with_settings("agent", "dir = \"~/.ag\"\nfile = \"sub/settings.json\"\ndefaults = { a = 1 }"),
        ];
        for case in cases {
            assert!(parse(&case).is_err(), "expected parse failure for:\n{case}");
            assert!(agent_settings(&case).is_err(), "expected agent_settings failure for:\n{case}");
        }
    }
}
