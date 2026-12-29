//! Typed sandbox configuration (`sandbox.toml`), validation, and paths.
//!
//! Configuration fails closed: an invalid network mode falls back to
//! [`NetworkMode::Offline`] (never `Full`), and mount paths are rejected if
//! they point at `/` or sensitive Yori/home directories.

pub use crate::mounts::validate_clone_source;
use crate::mounts::{derive_safe_name, is_safe_guest_name, unique_guest_name, validate_mount};
use crate::provider::SandboxError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Config file name inside `YORI_CONFIG_HOME`.
pub const SANDBOX_CONFIG_FILE: &str = "sandbox.toml";
/// Default display name for the local sandbox machine.
pub const DEFAULT_SANDBOX_NAME: &str = "Mac Sandbox";
/// Default vCPU count for the local sandbox VM.
pub const DEFAULT_CPUS: u32 = 4;
/// Default memory size in MiB for the local sandbox VM.
pub const DEFAULT_MEMORY_MIB: u64 = 4096;
/// Default sparse disk ceiling in GiB for the local sandbox VM.
pub const DEFAULT_DISK_GIB: u64 = 32;
/// Hard bounds for VM resources.
pub const MIN_CPUS: u32 = 1;
pub const MAX_CPUS: u32 = 32;
pub const MIN_MEMORY_MIB: u64 = 1024;
pub const MAX_MEMORY_MIB: u64 = 65536;
pub const MIN_DISK_GIB: u64 = 8;
pub const MAX_DISK_GIB: u64 = 256;
/// Maximum number of host project folders mounted into one sandbox.
pub const MAX_MOUNTS: usize = 32;

/// Host-side directories owned by Yori and the sandbox subsystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxPaths {
    pub yori_home: PathBuf,
    pub app_home: PathBuf,
    pub config_home: PathBuf,
    pub user_home: Option<PathBuf>,
}

impl SandboxPaths {
    /// Path to `YORI_CONFIG_HOME/sandbox.toml`.
    pub fn config_file(&self) -> PathBuf {
        self.config_home.join(SANDBOX_CONFIG_FILE)
    }

    /// Root runtime state directory (`YORI_APP_HOME/sandbox`).
    pub fn sandbox_root(&self) -> PathBuf {
        self.app_home.join("sandbox")
    }

    /// Base Linux image directory (`YORI_APP_HOME/sandbox/images/debian-arm64`),
    /// overridable via `YORI_SANDBOX_IMAGE_DIR` for tests and local builds.
    pub fn image_dir(&self) -> PathBuf {
        if let Some(over) = env_path("YORI_SANDBOX_IMAGE_DIR") {
            return over;
        }
        self.sandbox_root().join("images").join("debian-arm64")
    }

    /// Single default sandbox instance directory (`YORI_APP_HOME/sandbox/default`).
    pub fn instance_dir(&self) -> PathBuf {
        self.sandbox_root().join("default")
    }

    /// Path to the detached helper's Unix control socket.
    pub fn control_socket(&self) -> PathBuf {
        self.instance_dir().join("vm.sock")
    }

    /// Path to the mutable APFS-cloned ext4 root disk image.
    pub fn disk_image(&self) -> PathBuf {
        self.instance_dir().join("disk.img")
    }

    /// Path to the read-only VirtioFS bootstrap directory.
    pub fn seed_dir(&self) -> PathBuf {
        self.instance_dir().join("seed")
    }

    /// Path to the supervisor runtime state JSON file.
    pub fn state_file(&self) -> PathBuf {
        self.instance_dir().join("state.json")
    }

    /// Path to the VM serial console log.
    pub fn console_log(&self) -> PathBuf {
        self.instance_dir().join("console.log")
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// How `This Mac` and `Mac Sandbox` appear in the sidebar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostVisibility {
    /// Show both `This machine` and the sandbox in the sidebar.
    #[default]
    Both,
    /// Hide `This machine` while the sandbox is enabled; sandbox is the default.
    SandboxOnly,
}

impl HostVisibility {
    /// Toggle between showing both and showing only the sandbox.
    pub fn toggled(self) -> Self {
        match self {
            Self::Both => Self::SandboxOnly,
            Self::SandboxOnly => Self::Both,
        }
    }
}

/// Configurable network isolation policy for the sandbox VM.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkMode {
    /// Full internet access in/out, with host-side blocking of RFC1918,
    /// loopback, link-local, and local LAN subnets.
    #[default]
    Internet,
    /// No virtual NIC attached; Yori remains connected over VirtioVsock only.
    Offline,
    /// Standard NAT without LAN filtering (explicit opt-in).
    Full,
}

impl NetworkMode {
    /// Cycle through network modes in UI order.
    pub fn next(self) -> Self {
        match self {
            Self::Internet => Self::Offline,
            Self::Offline => Self::Full,
            Self::Full => Self::Internet,
        }
    }
}

/// A host project folder mounted read-write into `/workspace/<guest_name>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MountSpec {
    pub host_path: PathBuf,
    pub guest_name: String,
}

/// Complete sandbox configuration stored in `YORI_CONFIG_HOME/sandbox.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SandboxConfig {
    pub enabled: bool,
    pub name: String,
    pub visibility: HostVisibility,
    pub network: NetworkMode,
    pub cpus: u32,
    pub memory_mib: u64,
    pub disk_gib: u64,
    pub rosetta: bool,
    #[serde(default)]
    pub mounts: Vec<MountSpec>,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            name: DEFAULT_SANDBOX_NAME.to_string(),
            visibility: HostVisibility::Both,
            network: NetworkMode::Internet,
            cpus: DEFAULT_CPUS,
            memory_mib: DEFAULT_MEMORY_MIB,
            disk_gib: DEFAULT_DISK_GIB,
            rosetta: true,
            mounts: Vec::new(),
        }
    }
}

impl SandboxConfig {
    /// Parse `sandbox.toml` text, returning clamped/validated config plus any
    /// non-fatal parse diagnostics. Unknown/invalid network values fail closed
    /// to [`NetworkMode::Offline`].
    pub fn parse(text: &str) -> (Self, Vec<String>) {
        let mut problems = Vec::new();
        let Ok(value) = text.parse::<toml::Table>() else {
            problems.push("sandbox.toml could not be parsed; failing closed to offline defaults".into());
            let safe = Self { network: NetworkMode::Offline, ..Self::default() };
            return (safe, problems);
        };
        let mut cfg = Self::default();
        cfg.apply_identity(&value, &mut problems);
        cfg.apply_policies(&value, &mut problems);
        cfg.apply_resources(&value);
        if let Some(arr) = value.get("mounts").and_then(toml::Value::as_array) {
            for item in arr.iter().take(MAX_MOUNTS) {
                parse_mount_entry(item, &mut cfg.mounts, &mut problems);
            }
        }
        (cfg, problems)
    }

    fn apply_identity(&mut self, value: &toml::Table, problems: &mut Vec<String>) {
        if let Some(v) = value.get("enabled").and_then(toml::Value::as_bool) {
            self.enabled = v;
        }
        if let Some(v) = value.get("name").and_then(toml::Value::as_str) {
            let trimmed = v.trim();
            if !trimmed.is_empty() && trimmed.len() <= 64 {
                self.name = trimmed.to_string();
            } else {
                problems.push("sandbox.toml: name must be 1..=64 characters".into());
            }
        }
    }

    fn apply_policies(&mut self, value: &toml::Table, problems: &mut Vec<String>) {
        if let Some(raw) = value.get("visibility") {
            match raw.as_str() {
                Some("both") => self.visibility = HostVisibility::Both,
                Some("sandbox_only") => self.visibility = HostVisibility::SandboxOnly,
                _ => problems.push("sandbox.toml: invalid visibility; keeping default".into()),
            }
        }
        if let Some(raw) = value.get("network") {
            match raw.as_str() {
                Some("internet") => self.network = NetworkMode::Internet,
                Some("offline") => self.network = NetworkMode::Offline,
                Some("full") => self.network = NetworkMode::Full,
                _ => {
                    self.network = NetworkMode::Offline;
                    problems.push("sandbox.toml: invalid network value; failing closed to offline".into());
                }
            }
        }
    }

    fn apply_resources(&mut self, value: &toml::Table) {
        if let Some(v) = value.get("cpus").and_then(toml::Value::as_integer) {
            self.cpus = (v.clamp(i64::from(MIN_CPUS), i64::from(MAX_CPUS))) as u32;
        }
        if let Some(v) = value.get("memory_mib").and_then(toml::Value::as_integer) {
            self.memory_mib = (v.clamp(MIN_MEMORY_MIB as i64, MAX_MEMORY_MIB as i64)) as u64;
        }
        if let Some(v) = value.get("disk_gib").and_then(toml::Value::as_integer) {
            self.disk_gib = (v.clamp(MIN_DISK_GIB as i64, MAX_DISK_GIB as i64)) as u64;
        }
        if let Some(v) = value.get("rosetta").and_then(toml::Value::as_bool) {
            self.rosetta = v;
        }
    }

    /// Load `sandbox.toml` from disk; returns defaults when genuinely absent,
    /// and fails closed (`NetworkMode::Offline`) on unreadable or invalid UTF-8 files.
    pub fn load(path: &Path) -> (Self, Vec<String>) {
        match fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => (Self::default(), Vec::new()),
            Err(err) => (
                Self { network: NetworkMode::Offline, ..Self::default() },
                vec![format!("could not read sandbox.toml (failing closed to offline): {err}")],
            ),
        }
    }

    /// Serialize and atomically persist `sandbox.toml` with private permissions.
    pub fn save(&self, path: &Path) -> Result<(), SandboxError> {
        let encoded = toml::to_string_pretty(self)
            .map_err(|e| SandboxError::Config(format!("failed to encode sandbox.toml: {e}")))?;
        atomic_write_private(path, encoded.as_bytes())
    }

    /// Validate mounts and resource limits against host paths before booting.
    pub fn validate(&self, paths: &SandboxPaths) -> Result<(), SandboxError> {
        if self.name.trim().is_empty() || self.name.len() > 64 {
            return Err(SandboxError::Config("sandbox name must be 1..=64 characters".into()));
        }
        if self.mounts.len() > MAX_MOUNTS {
            return Err(SandboxError::Config(format!("at most {MAX_MOUNTS} project mounts allowed")));
        }
        let mut seen_names = BTreeSet::new();
        for mount in &self.mounts {
            validate_mount(mount, paths)?;
            if !seen_names.insert(mount.guest_name.clone()) {
                return Err(SandboxError::Config(format!("duplicate mount name '{}'", mount.guest_name)));
            }
        }
        Ok(())
    }

    /// Build a validated [`MountSpec`] from a host directory path, deriving a
    /// safe unique guest folder name.
    pub fn add_mount(&mut self, host_path: PathBuf, paths: &SandboxPaths) -> Result<MountSpec, SandboxError> {
        let base_name = derive_safe_name(&host_path)?;
        let guest_name = unique_guest_name(&base_name, &self.mounts);
        let spec = MountSpec { host_path, guest_name };
        validate_mount(&spec, paths)?;
        if self.mounts.iter().any(|m| m.host_path == spec.host_path) {
            return Err(SandboxError::Config("that project folder is already mounted".into()));
        }
        if self.mounts.len() >= MAX_MOUNTS {
            return Err(SandboxError::Config(format!("at most {MAX_MOUNTS} project mounts allowed")));
        }
        self.mounts.push(spec.clone());
        Ok(spec)
    }

    /// Remove a mount by its guest name.
    pub fn remove_mount(&mut self, guest_name: &str) -> bool {
        let before = self.mounts.len();
        self.mounts.retain(|m| m.guest_name != guest_name);
        self.mounts.len() != before
    }
}

fn parse_mount_entry(item: &toml::Value, mounts: &mut Vec<MountSpec>, problems: &mut Vec<String>) {
    let Some(table) = item.as_table() else {
        problems.push("sandbox.toml: mount entry must be a table".into());
        return;
    };
    let Some(host_path) = table.get("host_path").and_then(toml::Value::as_str) else {
        problems.push("sandbox.toml: mount entry missing host_path".into());
        return;
    };
    let Some(guest_name) = table.get("guest_name").and_then(toml::Value::as_str) else {
        problems.push("sandbox.toml: mount entry missing guest_name".into());
        return;
    };
    if !is_safe_guest_name(guest_name) {
        problems.push(format!("sandbox.toml: ignoring unsafe mount guest_name '{guest_name}'"));
        return;
    }
    mounts.push(MountSpec { host_path: PathBuf::from(host_path), guest_name: guest_name.into() });
}

/// Atomically write a private file (`0600` on Unix) via sibling temp file + rename.
pub(crate) fn atomic_write_private(path: &Path, bytes: &[u8]) -> Result<(), SandboxError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| SandboxError::Io(format!("create dir {}: {e}", parent.display())))?;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("tmp.{}.{seq}", std::process::id()));
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| SandboxError::Io(format!("write {}: {e}", tmp.display())))?;
        f.write_all(bytes).and_then(|()| f.sync_all()).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            SandboxError::Io(format!("sync {}: {e}", tmp.display()))
        })?;
    }
    #[cfg(not(unix))]
    {
        fs::write(&tmp, bytes).map_err(|e| SandboxError::Io(format!("write {}: {e}", tmp.display())))?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        SandboxError::Io(format!("rename to {}: {e}", path.display()))
    })
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
