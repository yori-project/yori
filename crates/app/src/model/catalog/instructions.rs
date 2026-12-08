//! Global user instructions metadata for catalog agents, used by `just
//! install` to update helper-shell guidance for installed agents.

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Raw {
    dir: String,
    #[serde(default)]
    env: Option<String>,
    file: String,
}

/// Validates an optional `instructions` block from `catalog.toml`.
pub(super) fn checked(id: &str, kind: Kind, raw: Option<Raw>) -> Result<Option<Instructions>, String> {
    let Some(raw) = raw else { return Ok(None) };
    if kind != Kind::Agent {
        return Err(format!("catalog entry {id}: only agents may set instructions"));
    }
    if !valid_dir(&raw.dir) {
        return Err(format!("catalog entry {id}: instructions.dir must start with ~/ without .."));
    }
    if !valid_file(&raw.file) {
        return Err(format!("catalog entry {id}: instructions.file must be a plain filename"));
    }
    if !valid_env(raw.env.as_deref()) {
        return Err(format!("catalog entry {id}: instructions.env must be a valid variable name"));
    }
    Ok(Some(Instructions { dir: raw.dir, env: raw.env, file: raw.file }))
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
