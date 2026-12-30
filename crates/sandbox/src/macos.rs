//! macOS sandbox recipe powered by Apple `Virtualization.framework` via the
//! detached `yori-vm` Swift helper binary.

use crate::config::{MountSpec, NetworkMode, SandboxConfig, SandboxPaths, atomic_write_private};
use crate::download::download_signed_image_with_progress;
use crate::identity::{derive_key_fingerprint, load_persisted_identity};
use crate::image::{
    ImageStatus, allow_unsigned_dev_images, base_image_is_current, boot_config_hash, create_private_dir,
    ensure_instance_disk, inspect_base_image, inspect_base_image_quick, stage_seed_dir,
};
use crate::macos_helper::{
    acquire_instance_lock, is_terminated, is_vm_lock_held, package_host_project, spawn_detached_helper,
};
use crate::protocol::{ControlRequest, ControlResponse, send_request};
use crate::provider::{
    CloneOutcome, HostIdentity, RecipeKind, SandboxError, SandboxPhase, SandboxProgress, SandboxProvider, SandboxStatus,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

pub use crate::macos_helper::{YORI_VM_BIN_ENV, locate_helper};

const CONTROL_TIMEOUT: Duration = Duration::from_secs(5);
const BOOT_TIMEOUT: Duration = Duration::from_secs(60);
const CLONE_TIMEOUT: Duration = Duration::from_secs(120);

/// JSON payload passed to `yori-vm run --launch <path>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchSpec {
    pub state_dir: PathBuf,
    pub control_socket: PathBuf,
    pub console_log: PathBuf,
    pub kernel: PathBuf,
    pub initrd: PathBuf,
    pub disk: PathBuf,
    pub seed_dir: PathBuf,
    pub cpus: u32,
    pub memory_mib: u64,
    pub network: NetworkMode,
    pub rosetta: bool,
    pub config_hash: String,
    pub mounts: Vec<MountSpec>,
}

/// Apple Silicon `Virtualization.framework` provider.
pub struct MacOsVirtualizationProvider {
    paths: SandboxPaths,
}

impl MacOsVirtualizationProvider {
    pub fn new(paths: SandboxPaths) -> Self {
        Self { paths }
    }

    fn query_live(&self) -> Option<ControlResponse> {
        let sock = self.paths.control_socket();
        if !sock.exists() {
            return None;
        }
        send_request(&sock, &ControlRequest::Status, CONTROL_TIMEOUT).ok()
    }

    fn status_from_reply(&self, reply: &ControlResponse) -> SandboxStatus {
        let (cfg, _) = SandboxConfig::load(&self.paths.config_file());
        let wanted_hash = boot_config_hash(&cfg);
        let restart_needed = reply.config_hash.as_deref().is_some_and(|running| running != wanted_hash);
        match reply.phase.as_str() {
            "running" => match reply.endpoint() {
                Some(ep) => SandboxStatus::running(ep, restart_needed),
                None => SandboxStatus::starting("waiting for sandbox daemon key"),
            },
            "starting" => SandboxStatus::starting("booting Linux sandbox VM"),
            "stopping" => SandboxStatus {
                phase: SandboxPhase::Stopping,
                endpoint: None,
                detail: Some("stopping sandbox VM".into()),
                restart_needed: false,
            },
            _ => SandboxStatus::error(reply.error.clone().unwrap_or_else(|| "sandbox helper reported an error".into())),
        }
    }

    fn prepare_launch(
        &self,
        config: &SandboxConfig,
        host: &HostIdentity,
        on_progress: &mut dyn FnMut(SandboxProgress),
    ) -> Result<(PathBuf, PathBuf), SandboxError> {
        let image = resolve_base_image(&self.paths.image_dir(), on_progress)?;
        let helper = locate_helper()?;
        on_progress(SandboxProgress::indeterminate("Preparing isolated sandbox disk…"));
        create_private_dir(&self.paths.instance_dir())?;
        ensure_instance_disk(&image.rootfs, &self.paths.disk_image(), config.disk_gib)?;
        stage_seed_dir(&self.paths, config, host)?;

        let sock = self.paths.control_socket();
        if sock.exists() {
            let _ = fs::remove_file(&sock);
        }
        let launch_path = self.write_launch_spec(config, &image, sock)?;
        Ok((helper, launch_path))
    }

    fn write_launch_spec(
        &self,
        config: &SandboxConfig,
        image: &crate::image::BaseImageLayout,
        control_socket: PathBuf,
    ) -> Result<PathBuf, SandboxError> {
        let canonical_mounts = canonicalize_and_validate_mounts(&config.mounts, &self.paths)?;
        let spec = LaunchSpec {
            state_dir: self.paths.instance_dir(),
            control_socket,
            console_log: self.paths.console_log(),
            kernel: image.kernel.clone(),
            initrd: image.initrd.clone(),
            disk: self.paths.disk_image(),
            seed_dir: self.paths.seed_dir(),
            cpus: config.cpus,
            memory_mib: config.memory_mib,
            network: config.network,
            rosetta: config.rosetta,
            config_hash: boot_config_hash(config),
            mounts: canonical_mounts,
        };
        let launch_path = self.paths.instance_dir().join("launch.json");
        let encoded =
            serde_json::to_vec_pretty(&spec).map_err(|e| SandboxError::Io(format!("encode launch.json: {e}")))?;
        atomic_write_private(&launch_path, &encoded)?;
        Ok(launch_path)
    }

    fn stop_locked(&self) -> Result<SandboxStatus, SandboxError> {
        let sock = self.paths.control_socket();
        if !sock.exists() {
            if is_vm_lock_held(&self.paths) {
                return Err(SandboxError::HelperFailed(
                    "sandbox supervisor holds vm.lock without a control socket".into(),
                ));
            }
            return Ok(SandboxStatus::off());
        }
        let reply = match send_request(&sock, &ControlRequest::Stop, CONTROL_TIMEOUT) {
            Ok(r) => r,
            Err(SandboxError::NotRunning(_)) if !is_vm_lock_held(&self.paths) => {
                let _ = fs::remove_file(&sock);
                return Ok(SandboxStatus::off());
            }
            Err(err) => return Err(err),
        };
        let pid = reply.pid.filter(|&p| p > 0);
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            if is_terminated(pid, &sock, &self.paths) {
                let _ = fs::remove_file(&sock);
                return Ok(SandboxStatus::off());
            }
            thread::sleep(Duration::from_millis(150));
        }
        Err(SandboxError::HelperFailed(
            "sandbox VM did not terminate within 15 s; keeping control socket intact".into(),
        ))
    }

    fn wait_for_ready(&self, deadline: Instant) -> Result<SandboxStatus, SandboxError> {
        while Instant::now() < deadline {
            if let Some(reply) = self.query_live() {
                if reply.phase == "running" && reply.endpoint().is_some() {
                    return Ok(self.status_from_reply(&reply));
                }
                if reply.phase == "error" {
                    let msg = reply.error.unwrap_or_else(|| "sandbox failed during boot".into());
                    return Err(SandboxError::HelperFailed(msg));
                }
            }
            thread::sleep(Duration::from_millis(200));
        }
        Err(SandboxError::HelperFailed(format!(
            "sandbox VM did not become ready within {} s (see {})",
            BOOT_TIMEOUT.as_secs(),
            self.paths.console_log().display()
        )))
    }
}

impl SandboxProvider for MacOsVirtualizationProvider {
    fn recipe(&self) -> RecipeKind {
        RecipeKind::MacOsVirtualization
    }

    fn is_supported(&self) -> bool {
        cfg!(all(target_os = "macos", target_arch = "aarch64"))
    }

    fn status(&self) -> SandboxStatus {
        if let Some(reply) = self.query_live() {
            return self.status_from_reply(&reply);
        }
        if is_vm_lock_held(&self.paths) {
            return SandboxStatus::starting("sandbox VM supervisor is active");
        }
        match inspect_base_image_quick(&self.paths.image_dir()) {
            ImageStatus::Ready(_) => SandboxStatus::off(),
            ImageStatus::Missing(why) => SandboxStatus::image_missing(why),
            ImageStatus::Corrupt(why) => SandboxStatus::error(why),
        }
    }

    fn start(&self, config: &SandboxConfig, host: &HostIdentity) -> Result<SandboxStatus, SandboxError> {
        self.start_with_progress(config, host, &mut |_| {})
    }

    fn start_with_progress(
        &self,
        config: &SandboxConfig,
        host: &HostIdentity,
        on_progress: &mut dyn FnMut(SandboxProgress),
    ) -> Result<SandboxStatus, SandboxError> {
        if !self.is_supported() {
            return Err(SandboxError::UnsupportedPlatform(
                "Apple Virtualization.framework requires macOS on Apple Silicon".into(),
            ));
        }
        let _lock = acquire_instance_lock(&self.paths)?;
        if let Some(reply) = self.query_live()
            && reply.phase == "running"
            && reply.endpoint().is_some()
        {
            return Ok(self.status_from_reply(&reply));
        }
        if is_vm_lock_held(&self.paths) {
            on_progress(SandboxProgress::indeterminate("Waiting for sandbox VM to finish booting…"));
            return self.wait_for_ready(Instant::now() + BOOT_TIMEOUT);
        }
        let (helper, launch_path) = self.prepare_launch(config, host, on_progress)?;
        on_progress(SandboxProgress::indeterminate("Booting Linux sandbox VM…"));
        spawn_detached_helper(&helper, &launch_path)?;
        on_progress(SandboxProgress::indeterminate("Waiting for sandbox daemon…"));
        self.wait_for_ready(Instant::now() + BOOT_TIMEOUT)
    }

    fn stop(&self) -> Result<SandboxStatus, SandboxError> {
        let _lock = acquire_instance_lock(&self.paths)?;
        self.stop_locked()
    }

    fn reset(&self) -> Result<SandboxStatus, SandboxError> {
        let _lock = acquire_instance_lock(&self.paths)?;
        self.stop_locked()?;
        let disk = self.paths.disk_image();
        if disk.exists() {
            fs::remove_file(&disk).map_err(|e| SandboxError::Io(format!("remove sandbox disk: {e}")))?;
        }
        let state = self.paths.state_file();
        if state.exists() {
            let _ = fs::remove_file(&state);
        }
        let staged_daemon = self.paths.seed_dir().join("yori-linux-aarch64");
        if staged_daemon.exists() {
            let _ = fs::remove_file(&staged_daemon);
        }
        Ok(self.status())
    }

    fn repair_base_image(&self) -> Result<SandboxStatus, SandboxError> {
        self.repair_base_image_with_progress(&mut |_| {})
    }

    fn repair_base_image_with_progress(
        &self,
        on_progress: &mut dyn FnMut(SandboxProgress),
    ) -> Result<SandboxStatus, SandboxError> {
        let _lock = acquire_instance_lock(&self.paths)?;
        download_signed_image_with_progress(&self.paths.image_dir(), on_progress)?;
        Ok(self.status())
    }

    fn clone_project(&self, host_folder: &Path, project_name: &str) -> Result<CloneOutcome, SandboxError> {
        let sock = self.paths.control_socket();
        if !sock.exists() {
            return Err(SandboxError::NotRunning("start Mac Sandbox before cloning a project".into()));
        }
        self.verify_running_identity()?;
        let staging = self.paths.instance_dir().join("staging");
        create_private_dir(&staging)?;

        let (bundle_path, is_git) = package_host_project(host_folder, &staging, project_name)?;
        let req = ControlRequest::CloneProject {
            project_name: project_name.to_string(),
            bundle_path: bundle_path.to_string_lossy().into_owned(),
            is_git,
        };
        let reply = send_request(&sock, &req, CLONE_TIMEOUT);
        let _ = fs::remove_file(&bundle_path);

        let reply = reply?;
        if !reply.ok {
            return Err(SandboxError::HelperFailed(reply.error.unwrap_or_else(|| "clone into sandbox failed".into())));
        }
        reply
            .clone_outcome()
            .ok_or_else(|| SandboxError::HelperFailed("sandbox clone succeeded without guest path".into()))
    }
}

fn resolve_base_image(
    image_dir: &Path,
    on_progress: &mut dyn FnMut(SandboxProgress),
) -> Result<crate::image::BaseImageLayout, SandboxError> {
    match inspect_base_image(image_dir) {
        ImageStatus::Ready(layout) if base_image_is_current(&layout.version) || allow_unsigned_dev_images() => {
            Ok(layout)
        }
        ImageStatus::Ready(_) | ImageStatus::Missing(_) => download_signed_image_with_progress(image_dir, on_progress),
        ImageStatus::Corrupt(why) => Err(SandboxError::ImageCorrupt(why)),
    }
}

fn canonicalize_and_validate_mounts(
    mounts: &[MountSpec],
    paths: &SandboxPaths,
) -> Result<Vec<MountSpec>, SandboxError> {
    mounts
        .iter()
        .map(|m| {
            let canon = fs::canonicalize(&m.host_path)
                .map_err(|e| SandboxError::Config(format!("mount '{}' is inaccessible: {e}", m.host_path.display())))?;
            let spec = MountSpec { host_path: canon, guest_name: m.guest_name.clone() };
            crate::mounts::validate_mount(&spec, paths)?;
            Ok(spec)
        })
        .collect()
}

impl MacOsVirtualizationProvider {
    fn verify_running_identity(&self) -> Result<(), SandboxError> {
        let persisted = load_persisted_identity(&self.paths).ok_or_else(|| {
            SandboxError::Config("sandbox identity is not verified yet; wait for pairing before cloning".into())
        })?;
        let reply = self
            .query_live()
            .ok_or_else(|| SandboxError::NotRunning("start Mac Sandbox before cloning a project".into()))?;
        let ep = reply
            .endpoint()
            .ok_or_else(|| SandboxError::NotRunning("sandbox VM is not ready for project cloning".into()))?;
        let live_fp = derive_key_fingerprint(&ep.public_key)?;
        if ep.public_key != persisted.public_key || live_fp != persisted.fingerprint {
            return Err(SandboxError::Config(
                "refusing to clone into sandbox with unverified device key; use Reset disk".into(),
            ));
        }
        Ok(())
    }
}
