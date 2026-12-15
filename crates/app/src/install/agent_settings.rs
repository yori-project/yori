//! Merging default JSON settings into installed agents' configuration files on
//! `just install` (for example, configuring terminal title reporting so Yori
//! tabs show the agent's session title).
//!
//! Reads the shipped catalog (`model::catalog::SHIPPED`) for agent settings
//! locations and default keys so no program names live in code. Only agents
//! whose config directory already exists on disk are touched; existing keys are
//! never overwritten, file permissions and symlinks are kept intact, and a file
//! that is not a valid JSON object is refused and left untouched.

use super::agents::{NEW_FILE_MODE, existing_file_mode, resolve_config_dir};
use super::at;
use super::into_place::write_into_place;
use crate::model::catalog::{AgentSettings, SHIPPED, agent_settings};
use serde_json::{Map, Value};
use std::ffi::OsString;
use std::io;
use std::path::Path;

/// Merges catalog default JSON settings for every agent whose configuration
/// directory already exists under `home` (or its environment override from
/// `var`), returning the display names of the agents whose settings changed.
pub fn update_agent_settings(home: &Path, var: impl Fn(&str) -> Option<OsString>) -> io::Result<Vec<String>> {
    let entries = agent_settings(SHIPPED).map_err(io::Error::other)?;
    update_entries(&entries, home, var)
}

fn update_entries(
    entries: &[(String, AgentSettings)],
    home: &Path,
    var: impl Fn(&str) -> Option<OsString>,
) -> io::Result<Vec<String>> {
    let mut updated = Vec::new();
    for (name, settings) in entries {
        let Some(dir) = resolve_config_dir(home, &settings.dir, settings.env.as_deref(), &var) else { continue };
        if !dir.is_dir() {
            continue;
        }
        if merge_settings_file(&dir.join(&settings.file), &settings.defaults)? {
            updated.push(name.clone());
        }
    }
    Ok(updated)
}

fn merge_settings_file(path: &Path, defaults: &Map<String, Value>) -> io::Result<bool> {
    if path.symlink_metadata().is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        let text = format_object(defaults)?;
        write_into_place(path, text.as_bytes(), NEW_FILE_MODE)?;
        return Ok(true);
    }
    // The file a link leads to, so the rename never replaces the link.
    let real = std::fs::canonicalize(path).map_err(at("finding", path))?;
    let existing = std::fs::read_to_string(&real).map_err(at("reading", path))?;
    let Some(next) = with_defaults(&existing, defaults).map_err(io::Error::other).map_err(at("updating", path))? else {
        return Ok(false);
    };
    let mode = existing_file_mode(&real, path)?;
    write_into_place(&real, next.as_bytes(), mode)?;
    Ok(true)
}

/// Inserts every missing key from `defaults` into the JSON object `existing`.
/// Returns `Ok(None)` when every default key is already present, leaving the
/// file untouched. Refuses invalid JSON or non-object roots.
pub fn with_defaults(existing: &str, defaults: &Map<String, Value>) -> Result<Option<String>, String> {
    let value: Value = serde_json::from_str(existing).map_err(|e| format!("isn't valid JSON: {e}"))?;
    let Value::Object(mut map) = value else {
        return Err("expected a JSON object at top level".into());
    };
    let mut changed = false;
    for (key, default) in defaults {
        if !map.contains_key(key) {
            map.insert(key.clone(), default.clone());
            changed = true;
        }
    }
    if !changed {
        return Ok(None);
    }
    let text = format_object(&map).map_err(|e| e.to_string())?;
    Ok(Some(text))
}

fn format_object(map: &Map<String, Value>) -> io::Result<String> {
    let mut text = serde_json::to_string_pretty(map).map_err(io::Error::other)?;
    text.push('\n');
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn scratch_home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("yori-agent-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        home
    }

    #[test]
    fn update_agent_settings_creates_file_only_when_dir_exists_and_is_idempotent() {
        let home = scratch_home("missing-and-create");
        // Missing dir is never created.
        let none = update_agent_settings(&home, |_| None).unwrap();
        assert!(none.is_empty(), "{none:?}");
        assert!(!home.join(".gemini/antigravity-cli").exists());

        // Existing dir gets settings.json with the default title command.
        std::fs::create_dir_all(home.join(".gemini/antigravity-cli")).unwrap();
        let first = update_agent_settings(&home, |_| None).unwrap();
        assert_eq!(first, ["Antigravity"]);

        let raw = std::fs::read_to_string(home.join(".gemini/antigravity-cli/settings.json")).unwrap();
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["title"], json!({ "type": "command", "command": "jq -r '.conversation_title // empty'" }));

        // Running again sees the key is already set and changes nothing.
        let second = update_agent_settings(&home, |_| None).unwrap();
        assert!(second.is_empty(), "{second:?}");
        assert_eq!(std::fs::read_to_string(home.join(".gemini/antigravity-cli/settings.json")).unwrap(), raw);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn existing_keys_and_user_title_are_preserved() {
        let home = scratch_home("preserve");
        let dir = home.join(".gemini/antigravity-cli");
        let file = dir.join("settings.json");
        std::fs::create_dir_all(&dir).unwrap();

        // Other keys kept when title is missing.
        std::fs::write(&file, "{\n  \"altScreenMode\": \"always\",\n  \"verbosity\": \"low\"\n}\n").unwrap();
        let updated = update_agent_settings(&home, |_| None).unwrap();
        assert_eq!(updated, ["Antigravity"]);
        let parsed: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(parsed["altScreenMode"], "always");
        assert_eq!(parsed["verbosity"], "low");
        assert_eq!(parsed["title"]["type"], "command");

        // An existing title setting (even disabled or custom) is never overwritten or reformatted.
        let custom = "{\"title\":{\"enabled\":false,\"command\":\"my-title.sh\"},\"verbosity\":\"low\"}";
        std::fs::write(&file, custom).unwrap();
        let updated = update_agent_settings(&home, |_| None).unwrap();
        assert!(updated.is_empty(), "{updated:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), custom);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn invalid_json_or_non_object_is_refused_and_left_untouched() {
        let home = scratch_home("invalid");
        let dir = home.join(".gemini/antigravity-cli");
        let file = dir.join("settings.json");
        std::fs::create_dir_all(&dir).unwrap();

        for bad in ["{not json", "[]", "\"text\"", ""] {
            std::fs::write(&file, bad).unwrap();
            let why = update_agent_settings(&home, |_| None).unwrap_err().to_string();
            assert!(why.contains("settings.json"), "{why}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), bad);
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn env_override_is_honored() {
        let home = scratch_home("env");
        let custom = home.join("custom-settings");
        std::fs::create_dir_all(&custom).unwrap();
        let mut defaults = Map::new();
        defaults.insert("title".into(), json!({ "type": "command", "command": "echo hi" }));
        let entries = vec![(
            "Test Agent".into(),
            AgentSettings {
                dir: "~/.test-agent".into(),
                env: Some("TEST_AGENT_DIR".into()),
                file: "settings.json".into(),
                defaults,
            },
        )];
        let updated = update_entries(&entries, &home, |name| {
            (name == "TEST_AGENT_DIR").then(|| custom.as_os_str().to_os_string())
        })
        .unwrap();
        assert_eq!(updated, ["Test Agent"]);
        assert!(custom.join("settings.json").is_file());
        assert!(!home.join(".test-agent").exists());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_settings_file_is_written_where_it_leads_and_keeps_its_mode() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        let home = scratch_home("linked");
        let dir = home.join(".gemini/antigravity-cli");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.json");
        let real = home.join("dotfiles-settings.json");
        std::fs::write(&real, "{}\n").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&real, &file).unwrap();

        let updated = update_agent_settings(&home, |_| None).unwrap();
        assert_eq!(updated, ["Antigravity"]);
        assert!(file.symlink_metadata().unwrap().is_symlink());
        let parsed: Value = serde_json::from_str(&std::fs::read_to_string(&real).unwrap()).unwrap();
        assert_eq!(parsed["title"]["type"], "command");
        assert_eq!(real.metadata().unwrap().permissions().mode() & 0o7777, 0o600);

        // A dangling symlink isn't replaced.
        std::fs::remove_file(&real).unwrap();
        assert!(update_agent_settings(&home, |_| None).is_err());
        assert!(file.symlink_metadata().unwrap().is_symlink());
        let _ = std::fs::remove_dir_all(&home);
    }
}
