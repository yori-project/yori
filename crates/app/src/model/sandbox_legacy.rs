//! One-time read helpers for legacy v0.2.x sandbox visibility and persisted
//! fingerprint files before the first daemon snapshot arrives.

use super::{HostVisibility, NetworkMode, ResourceMode, SandboxConfig};
use crate::model::machines::MachineId;
use yori_proto::keeping::OrUnknown;

pub(super) fn resolve_initial_visibility(
    saved: Option<&OrUnknown<HostVisibility>>,
    paths: &crate::paths::Paths,
) -> (HostVisibility, bool) {
    match saved {
        Some(OrUnknown::Known(vis)) => (*vis, true),
        Some(OrUnknown::Unknown(_)) => (HostVisibility::Both, false),
        None => match read_legacy_visibility(paths) {
            Some(HostVisibility::SandboxOnly) => (HostVisibility::SandboxOnly, true),
            Some(HostVisibility::Both) | None => (HostVisibility::Both, false),
        },
    }
}

pub(super) fn resolve_initial_sandbox_id(
    saved_id: Option<&str>,
    paths: &crate::paths::Paths,
) -> (Option<MachineId>, bool) {
    match saved_id {
        Some("") => (None, true),
        Some(id) => (Some(MachineId::new(id)), true),
        None => (read_persisted_sandbox_id(paths), false),
    }
}

pub(super) fn default_config() -> SandboxConfig {
    SandboxConfig {
        enabled: false,
        name: "Mac Sandbox".into(),
        network: NetworkMode::Internet,
        resource_mode: ResourceMode::Auto,
        cpus: 4,
        memory_mib: 4096,
        disk_gib: 32,
        rosetta: true,
        mounts: Vec::new(),
    }
}

/// One-time read of legacy v0.2.x `YORI_CONFIG_HOME/sandbox.toml`'s sidebar
/// `visibility` preference so upgrading users keep `SandboxOnly`.
pub(super) fn read_legacy_visibility(paths: &crate::paths::Paths) -> Option<HostVisibility> {
    let legacy = paths.config.join("sandbox.toml");
    let text = std::fs::read_to_string(legacy).ok()?;
    let table = text.parse::<toml::Table>().ok()?;
    match table.get("visibility").and_then(toml::Value::as_str) {
        Some("sandbox_only") => Some(HostVisibility::SandboxOnly),
        Some("both") => Some(HostVisibility::Both),
        _ => None,
    }
}

/// Synchronously read a persisted legacy v0.2.x sandbox machine fingerprint
/// from `YORI_APP_HOME/sandbox/default/state.json` when `layout.json` has not
/// cached one yet, so OSC 52 clipboard protection is active immediately at
/// startup. Daemon-owned state always arrives via `WatchSandbox`/`MachineList`.
pub(super) fn read_persisted_sandbox_id(paths: &crate::paths::Paths) -> Option<MachineId> {
    read_fingerprint_file(&paths.app_home.join("sandbox/default/state.json"))
}

fn read_fingerprint_file(path: &std::path::Path) -> Option<MachineId> {
    let text = std::fs::read_to_string(path).ok()?;
    let val = serde_json::from_str::<serde_json::Value>(&text).ok()?;
    let fp = val.get("fingerprint").and_then(serde_json::Value::as_str)?.trim().to_ascii_lowercase();
    (fp.len() == 16 && fp.bytes().all(|b| b.is_ascii_hexdigit())).then(|| MachineId::new(fp))
}
