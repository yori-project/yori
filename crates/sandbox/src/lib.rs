//! Cross-platform sandbox machine API and platform VM recipes.
//!
//! Each host operating system implements [`SandboxProvider`] through its own
//! recipe (Apple `Virtualization.framework` on macOS; Linux and Windows
//! recipes follow behind the same interface). All callers—`yori-app`'s bridge,
//! model, and tests—speak only to [`SandboxManager`] and the typed config and
//! status models here.

pub mod config;
pub mod download;
pub mod identity;
pub mod image;
pub mod linux;
pub mod macos;
mod macos_helper;
pub mod mounts;
pub mod protocol;
pub mod provider;
pub mod windows;

pub use config::{
    DEFAULT_CPUS, DEFAULT_DISK_GIB, DEFAULT_MEMORY_MIB, DEFAULT_SANDBOX_NAME, HostVisibility, MountSpec, NetworkMode,
    SANDBOX_CONFIG_FILE, SandboxConfig, SandboxPaths,
};
pub use identity::{
    PersistedSandboxIdentity, derive_key_fingerprint, load_persisted_identity, save_persisted_identity,
};
pub use image::{BaseImageLayout, ImageManifest, ImageStatus};
pub use provider::{
    CloneOutcome, HostIdentity, RecipeKind, SandboxEndpoint, SandboxError, SandboxPhase, SandboxProgress,
    SandboxProvider, SandboxStatus,
};

/// Return the [`RecipeKind`] for the current host OS.
pub fn host_recipe() -> RecipeKind {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        RecipeKind::MacOsVirtualization
    }
    #[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
    {
        RecipeKind::Unsupported("Apple Silicon (arm64) is required for Mac Sandbox")
    }
    #[cfg(target_os = "linux")]
    {
        RecipeKind::LinuxKvm
    }
    #[cfg(target_os = "windows")]
    {
        RecipeKind::WindowsWsl
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        RecipeKind::Unsupported("sandbox machines are not supported on this operating system")
    }
}

/// Construct the platform-appropriate [`SandboxProvider`] for the current host.
pub fn host_provider(paths: SandboxPaths) -> Box<dyn SandboxProvider> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        Box::new(macos::MacOsVirtualizationProvider::new(paths))
    }
    #[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
    {
        let _ = paths;
        Box::new(linux::UnsupportedProvider::new(RecipeKind::Unsupported(
            "Apple Silicon (arm64) is required for Mac Sandbox",
        )))
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxSandboxProvider::new(paths))
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsSandboxProvider::new(paths))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = paths;
        Box::new(linux::UnsupportedProvider::new(host_recipe()))
    }
}

/// High-level facade coordinating config persistence and a [`SandboxProvider`].
pub struct SandboxManager {
    paths: SandboxPaths,
    provider: Box<dyn SandboxProvider>,
}

impl SandboxManager {
    /// Build a manager backed by the current host's recipe.
    pub fn for_host(paths: SandboxPaths) -> Self {
        let provider = host_provider(paths.clone());
        Self { paths, provider }
    }

    /// Build a manager backed by a custom [`SandboxProvider`] (for tests).
    pub fn with_provider(paths: SandboxPaths, provider: Box<dyn SandboxProvider>) -> Self {
        Self { paths, provider }
    }

    /// The recipe backing this manager.
    pub fn recipe(&self) -> RecipeKind {
        self.provider.recipe()
    }

    /// Whether this host recipe is implemented and ready to run VMs.
    pub fn is_supported(&self) -> bool {
        self.provider.is_supported()
    }

    /// Sandbox host directories.
    pub fn paths(&self) -> &SandboxPaths {
        &self.paths
    }

    /// Load `sandbox.toml` (falling back to defaults if absent).
    pub fn load_config(&self) -> (SandboxConfig, Vec<String>) {
        SandboxConfig::load(&self.paths.config_file())
    }

    /// Persist `sandbox.toml` atomically with private permissions.
    pub fn save_config(&self, config: &SandboxConfig) -> Result<(), SandboxError> {
        config.save(&self.paths.config_file())
    }

    /// Inspect lightweight base image availability without hashing the full disk.
    pub fn image_status(&self) -> ImageStatus {
        image::inspect_base_image_quick(&self.paths.image_dir())
    }

    /// Query the current live sandbox status without starting anything.
    pub fn status(&self) -> SandboxStatus {
        self.provider.status()
    }

    /// Start (or reconnect to an already-running) sandbox VM.
    pub fn start(&self, config: &SandboxConfig, host: &HostIdentity) -> Result<SandboxStatus, SandboxError> {
        config.validate(&self.paths)?;
        self.provider.start(config, host)
    }

    /// Start (or reconnect to an already-running) sandbox VM while streaming
    /// live progress updates.
    pub fn start_with_progress(
        &self,
        config: &SandboxConfig,
        host: &HostIdentity,
        on_progress: &mut dyn FnMut(SandboxProgress),
    ) -> Result<SandboxStatus, SandboxError> {
        config.validate(&self.paths)?;
        self.provider.start_with_progress(config, host, on_progress)
    }

    /// Gracefully stop the running sandbox VM.
    pub fn stop(&self) -> Result<SandboxStatus, SandboxError> {
        self.provider.stop()
    }

    /// Stop the VM and wipe its mutable disk back to a fresh base-image clone.
    pub fn reset(&self) -> Result<SandboxStatus, SandboxError> {
        self.provider.reset()
    }

    /// Re-download and verify the signed base image without touching `disk.img`.
    pub fn repair_base_image(&self) -> Result<SandboxStatus, SandboxError> {
        self.provider.repair_base_image()
    }

    /// Re-download and verify the signed base image while streaming live
    /// progress updates.
    pub fn repair_base_image_with_progress(
        &self,
        on_progress: &mut dyn FnMut(SandboxProgress),
    ) -> Result<SandboxStatus, SandboxError> {
        self.provider.repair_base_image_with_progress(on_progress)
    }

    /// Clone a host project folder into the running sandbox's isolated disk.
    pub fn clone_project(
        &self,
        host_folder: &std::path::Path,
        project_name: Option<&str>,
    ) -> Result<CloneOutcome, SandboxError> {
        let name = config::validate_clone_source(host_folder, &self.paths, project_name)?;
        self.provider.clone_project(host_folder, &name)
    }
}
