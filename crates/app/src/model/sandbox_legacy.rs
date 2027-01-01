//! One-time bounded, non-blocking read helpers for legacy v0.2.x sandbox
//! visibility and persisted fingerprint files before the first daemon snapshot arrives.

use super::{HostVisibility, NetworkMode, ResourceMode, SandboxConfig};
use crate::model::machines::MachineId;
use yori_proto::keeping::OrUnknown;

const MAX_LEGACY_SANDBOX_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LegacyVisibility {
    Absent,
    Known(HostVisibility),
    Failed,
}

pub(super) fn resolve_initial_visibility(
    saved: Option<&OrUnknown<HostVisibility>>,
    paths: &crate::paths::Paths,
    allow_legacy_reads: bool,
) -> (HostVisibility, bool) {
    match saved {
        Some(OrUnknown::Known(vis)) => (*vis, true),
        Some(OrUnknown::Unknown(_)) => (HostVisibility::Both, false),
        None if allow_legacy_reads => match read_legacy_visibility(paths) {
            LegacyVisibility::Known(vis) => (vis, true),
            LegacyVisibility::Absent => (HostVisibility::Both, false),
            // Fail closed on unreadable/oversized/corrupt legacy `sandbox.toml`
            // without persisting the fallback so startup waits for the daemon
            // instead of immediately opening an implicit host shell.
            LegacyVisibility::Failed => (HostVisibility::SandboxOnly, false),
        },
        None => (HostVisibility::Both, false),
    }
}

pub(super) fn resolve_initial_sandbox_id(
    saved_id: Option<&str>,
    paths: &crate::paths::Paths,
    allow_legacy_reads: bool,
) -> (Option<MachineId>, bool) {
    match saved_id {
        Some("") => (None, true),
        Some(id) => (Some(MachineId::new(id)), true),
        None if allow_legacy_reads => (read_persisted_sandbox_id(paths), false),
        None => (None, false),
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
/// `visibility` preference so upgrading users keep `SandboxOnly` and migration
/// failures fail closed rather than looking like an absent file.
fn read_legacy_visibility(paths: &crate::paths::Paths) -> LegacyVisibility {
    let path = paths.config.join("sandbox.toml");
    let bytes = match crate::config::files::read_bytes(&path, MAX_LEGACY_SANDBOX_BYTES) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => {
            return if crate::config::files::links_to_nothing(&path) {
                LegacyVisibility::Failed
            } else {
                LegacyVisibility::Absent
            };
        }
        Err(_) => return LegacyVisibility::Failed,
    };
    let Ok(text) = String::from_utf8(bytes) else { return LegacyVisibility::Failed };
    let Ok(table) = text.parse::<toml::Table>() else { return LegacyVisibility::Failed };
    match table.get("visibility") {
        None => LegacyVisibility::Absent,
        Some(v) => match v.as_str() {
            Some("sandbox_only") => LegacyVisibility::Known(HostVisibility::SandboxOnly),
            Some("both") => LegacyVisibility::Known(HostVisibility::Both),
            _ => LegacyVisibility::Failed,
        },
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
    let text = read_bounded_utf8(path)?;
    let val = serde_json::from_str::<serde_json::Value>(&text).ok()?;
    let fp = val.get("fingerprint").and_then(serde_json::Value::as_str)?.trim().to_ascii_lowercase();
    (fp.len() == 16 && fp.bytes().all(|b| b.is_ascii_hexdigit())).then(|| MachineId::new(fp))
}

fn read_bounded_utf8(path: &std::path::Path) -> Option<String> {
    let bytes = crate::config::files::read_bytes(path, MAX_LEGACY_SANDBOX_BYTES).ok()??;
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn unsupported_hosts_skip_legacy_reads_and_fifo_legacy_files_never_block() {
        let root = std::env::temp_dir().join(format!("yori-app-sb-legacy-fifo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = crate::paths::Paths {
            yori_home: root.join("home"),
            app_home: root.join("app"),
            config: root.join("cfg"),
            home: Some(root.clone()),
        };
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::create_dir_all(paths.app_home.join("sandbox/default")).unwrap();
        std::fs::write(paths.config.join("sandbox.toml"), "visibility = \"sandbox_only\"\n").unwrap();
        std::fs::write(
            paths.app_home.join("sandbox/default/state.json"),
            r#"{"fingerprint":"0123456789abcdef","public_key":"test"}"#,
        )
        .unwrap();
        let unsupported = SandboxModel::load_initial_from(None, None, &paths, false);
        assert_eq!(unsupported.visibility, HostVisibility::Both);
        assert!(!unsupported.visibility_explicit && unsupported.verified_id.is_none() && unsupported.initial_loaded);

        // Oversized legacy sandbox.toml fails closed without persisting visibility or marking startup ready.
        let oversized = format!("# {}\nvisibility = \"sandbox_only\"\n", "a".repeat(70 * 1024));
        std::fs::write(paths.config.join("sandbox.toml"), oversized).unwrap();
        let failed = SandboxModel::load_initial_from(None, None, &paths, true);
        assert_eq!(failed.visibility, HostVisibility::SandboxOnly);
        assert!(!failed.visibility_explicit && !failed.initial_loaded);

        // Genuinely absent legacy sandbox.toml defaults to Both and leaves startup ready.
        std::fs::remove_file(paths.config.join("sandbox.toml")).unwrap();
        let absent = SandboxModel::load_initial_from(None, None, &paths, true);
        assert_eq!(absent.visibility, HostVisibility::Both);
        assert!(!absent.visibility_explicit && absent.initial_loaded);

        #[cfg(unix)]
        {
            for target in [paths.config.join("sandbox.toml"), paths.app_home.join("sandbox/default/state.json")] {
                let _ = std::fs::remove_file(&target);
                let c_path = std::ffi::CString::new(target.to_str().unwrap()).unwrap();
                assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
            }
            let nonblocking = SandboxModel::load_initial_from(None, None, &paths, true);
            assert_eq!(nonblocking.visibility, HostVisibility::SandboxOnly);
            assert!(!nonblocking.visibility_explicit && !nonblocking.initial_loaded);
            assert_eq!(nonblocking.verified_id, None);
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
