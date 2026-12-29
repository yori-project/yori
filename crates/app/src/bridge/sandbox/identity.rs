//! Host-authoritative sandbox identity verification and host key resolution.

use crate::model::machines::MachineId;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use yori_client::{Client, Options};
use yori_sandbox::{
    HostIdentity, PersistedSandboxIdentity, SandboxPaths, SandboxStatus, derive_key_fingerprint,
    load_persisted_identity, save_persisted_identity,
};

/// Verify and register the running sandbox's public key with the host client.
/// Persists `state.json` BEFORE calling `Client::add_machine` so a write error
/// or crash can never leave an unclassified paired sandbox machine.
pub(super) async fn register_verified(
    paths: &SandboxPaths,
    here: Option<&Arc<Client>>,
    name: &str,
    status: &mut SandboxStatus,
) -> Result<Option<MachineId>, String> {
    let existing = load_persisted_identity(paths);
    let Some(ep) = status.endpoint.as_mut() else {
        return Ok(existing.map(|id| MachineId::new(id.fingerprint)));
    };
    let candidate_fp = verify_against_persisted(&ep.public_key, existing.as_ref())?;
    let Some(client) = here else {
        return Ok(existing.map(|id| MachineId::new(id.fingerprint)));
    };
    if existing.is_none() {
        ensure_key_unclaimed(client, &candidate_fp).await?;
        let persisted =
            PersistedSandboxIdentity { fingerprint: candidate_fp.clone(), public_key: ep.public_key.clone() };
        save_persisted_identity(paths, &persisted).map_err(|e| format!("persist sandbox identity: {e}"))?;
    }
    let verified_id = add_machine_or_rollback(paths, client, ep, name, existing.is_none()).await?;
    if verified_id.as_str() != candidate_fp {
        return Err("host daemon derived an unexpected fingerprint for sandbox key".into());
    }
    ep.fingerprint = verified_id.as_str().to_string();
    Ok(Some(verified_id))
}

async fn add_machine_or_rollback(
    paths: &SandboxPaths,
    client: &Client,
    ep: &yori_sandbox::SandboxEndpoint,
    name: &str,
    created_state: bool,
) -> Result<MachineId, String> {
    match client.add_machine(&ep.public_key, name, std::slice::from_ref(&ep.udp_addr)).await {
        Ok(m) => Ok(MachineId::of(&m.fingerprint)),
        Err(e) => {
            if created_state
                && let Ok(fp) = derive_key_fingerprint(&ep.public_key)
                && let Ok(paired) = client.machines().await
                && !paired.iter().any(|m| MachineId::of(&m.fingerprint).as_str() == fp)
            {
                let _ = fs::remove_file(paths.state_file());
            }
            Err(format!("pairing sandbox failed: {e}"))
        }
    }
}

fn verify_against_persisted(public_key: &str, existing: Option<&PersistedSandboxIdentity>) -> Result<String, String> {
    let candidate_fp = derive_key_fingerprint(public_key).map_err(|e| e.to_string())?;
    if let Some(prev) = existing
        && (prev.public_key != public_key || prev.fingerprint != candidate_fp)
    {
        return Err(
            "sandbox reported a different device key than previously paired; use Reset disk to replace it".into()
        );
    }
    Ok(candidate_fp)
}

async fn ensure_key_unclaimed(client: &Client, candidate_fp: &str) -> Result<(), String> {
    if let Ok(this) = client.key().await
        && MachineId::of(&this.fingerprint).as_str() == candidate_fp
    {
        return Err("sandbox reported this host machine's own device key".into());
    }
    let paired = client.machines().await.map_err(|e| format!("inspect paired machines before sandbox pairing: {e}"))?;
    if paired.iter().any(|m| MachineId::of(&m.fingerprint).as_str() == candidate_fp) {
        return Err("sandbox key matches an already-paired machine; refusing to adopt it".into());
    }
    Ok(())
}

/// Obtain ONLY the host's public device key (never `device.key`) via the
/// connected `yori-client` (`Client::device_key`), falling back to `options.find_yori()`
/// only when no client is connected yet.
pub(super) async fn resolve_host_identity(
    here: Option<&Arc<Client>>,
    options: &Options,
) -> Result<HostIdentity, String> {
    let linux_daemon_bin =
        std::env::var_os("YORI_SANDBOX_LINUX_BIN").filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_file());
    if let Some(client) = here {
        let public_key = client.device_key().await.map_err(|e| format!("read host device key from daemon: {e}"))?;
        let host_name = client.key().await.map(|k| k.name).unwrap_or_else(|_| "mac".into());
        return Ok(HostIdentity { public_key: public_key.trim().to_string(), host_name, linux_daemon_bin });
    }
    let yori_bin = options.find_yori().await.unwrap_or_else(|| PathBuf::from("yori"));
    let home = options.home.clone();
    let public_key = read_key_from_cli(&yori_bin, &home)?;
    Ok(HostIdentity { public_key, host_name: "mac".into(), linux_daemon_bin })
}

fn read_key_from_cli(yori_bin: &Path, yori_home: &Path) -> Result<String, String> {
    let output = Command::new(yori_bin)
        .args(["key", "--json"])
        .env("YORI_HOME", yori_home)
        .output()
        .map_err(|e| format!("could not run `{}`: {e}", yori_bin.display()))?;
    if !output.status.success() {
        return Err(format!("`yori key --json` failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("invalid `yori key --json` output: {e}"))?;
    parsed
        .get("key")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| "`yori key --json` missing `key` field".to_string())
}
