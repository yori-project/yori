//! Windows x86_64 `YoriBrowser.exe` + `YoriBrowser.dll` discovery and versioned
//! installation into `%LOCALAPPDATA%\Yori\state\browser\<version>-<helper_hash>\`
//! (T10h.7, T10h.8).

use super::{download_verified_archive, fetch_verified_manifest, record_manifest};
use crate::model::browser::BrowserInstallProgress;
use crate::model::browser::manifest::file_sha256;
use std::path::{Path, PathBuf};
use std::process::Command;

const HELPER_DLL: &str = "YoriBrowser.dll";
const HELPER_EXE: &str = "YoriBrowser.exe";

/// Locate an up-to-date `YoriBrowser.exe` for the bundled `YoriBrowser.dll`.
pub(super) fn find_helper_bin(app_home: &Path) -> Option<PathBuf> {
    let base = app_home.join("browser");
    let current = std::fs::read_to_string(base.join("current")).ok()?;
    let dir = base.join(current.trim());
    let exe = dir.join(HELPER_EXE);
    let dll = dir.join(HELPER_DLL);
    let libcef = dir.join("libcef.dll");
    if !exe.is_file() || !dll.is_file() || !libcef.is_file() {
        return None;
    }
    if let Some(bundled) = bundled_helper_dll()
        && let Some(want) = file_sha256(&bundled)
        && file_sha256(&dll).as_deref() != Some(want.as_str())
    {
        return None;
    }
    Some(exe)
}

/// Download CEF via signed manifest, stage `<version>-<helper_hash>\` beside
/// `YoriBrowser.dll` and renamed `bootstrap.exe`, and prune older unused dirs.
pub(super) fn install(app_home: &Path, progress: &mut dyn FnMut(BrowserInstallProgress)) -> Result<PathBuf, String> {
    let base = app_home.join("browser");
    std::fs::create_dir_all(&base).map_err(|e| format!("create browser dir: {e}"))?;
    let (helper_dll, short_hash) = locate_bundled_helper()?;
    let manifest = fetch_verified_manifest(&base, progress)?;
    let archive = manifest
        .current_platform()
        .ok_or_else(|| "signed browser manifest has no entry for Windows x86_64".to_string())?;

    let folder_name = format!("{}-s{}-{short_hash}", sanitize_folder(&manifest.version), manifest.sequence);
    let tar_path = base.join("cef_runtime.tar.xz");
    download_verified_archive(archive, &tar_path, progress)?;

    let final_dir = stage_windows_runtime(&base, &tar_path, &helper_dll, &folder_name, progress)?;
    let _ = std::fs::write(base.join("current"), format!("{folder_name}\n"));
    record_manifest(&base, &manifest);
    prune_old_versions(&base, &folder_name);
    Ok(final_dir.join(HELPER_EXE))
}

fn locate_bundled_helper() -> Result<(PathBuf, String), String> {
    let helper_dll = bundled_helper_dll().ok_or_else(|| {
        format!("{HELPER_DLL} was not found beside Yori.exe (it may have been removed by security software).")
    })?;
    let helper_sha = file_sha256(&helper_dll).ok_or_else(|| format!("could not read {HELPER_DLL}"))?;
    let short_hash = helper_sha[..helper_sha.len().min(12)].to_string();
    Ok((helper_dll, short_hash))
}

fn stage_windows_runtime(
    base: &Path,
    tar_path: &Path,
    helper_dll: &Path,
    folder_name: &str,
    progress: &mut dyn FnMut(BrowserInstallProgress),
) -> Result<PathBuf, String> {
    let final_dir = base.join(folder_name);
    let staging = base.join(format!("{folder_name}.staging"));
    let unpack = base.join("cef-unpack");
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&unpack);
    std::fs::create_dir_all(&staging).map_err(|e| format!("create staging dir: {e}"))?;
    std::fs::create_dir_all(&unpack).map_err(|e| format!("create unpack dir: {e}"))?;

    progress(BrowserInstallProgress::indeterminate("Extracting Chromium runtime…"));
    run_tar_xz(tar_path, &unpack)?;
    let _ = std::fs::remove_file(tar_path);

    progress(BrowserInstallProgress::indeterminate("Assembling YoriBrowser runtime…"));
    copy_dir_contents(&unpack.join("Release"), &staging)?;
    copy_dir_contents(&unpack.join("Resources"), &staging)?;
    let _ = std::fs::remove_dir_all(&unpack);

    let bootstrap = staging.join("bootstrap.exe");
    if !bootstrap.is_file() {
        return Err("CEF archive missing bootstrap.exe".into());
    }
    std::fs::copy(&bootstrap, staging.join(HELPER_EXE)).map_err(|e| format!("copy {HELPER_EXE}: {e}"))?;
    std::fs::copy(helper_dll, staging.join(HELPER_DLL)).map_err(|e| format!("copy {HELPER_DLL}: {e}"))?;
    let _ = std::fs::remove_dir_all(&final_dir);
    std::fs::rename(&staging, &final_dir).map_err(|e| format!("install browser runtime dir: {e}"))?;
    Ok(final_dir)
}

fn bundled_helper_dll() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.with_file_name(HELPER_DLL);
    candidate.is_file().then_some(candidate)
}

fn sanitize_folder(version: &str) -> String {
    version.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).collect()
}

fn run_tar_xz(tar_path: &Path, unpack: &Path) -> Result<(), String> {
    let out = Command::new("tar.exe")
        .args(["-xJf"])
        .arg(tar_path)
        .arg("-C")
        .arg(unpack)
        .arg("--strip-components=1")
        .output()
        .map_err(|e| format!("tar.exe: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("tar.exe failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

fn copy_dir_contents(src: &Path, dst: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            std::fs::create_dir_all(&to).map_err(|e| format!("mkdir {}: {e}", to.display()))?;
            copy_dir_contents(&from, &to)?;
        } else {
            std::fs::copy(&from, &to).map_err(|e| format!("copy {}: {e}", from.display()))?;
        }
    }
    Ok(())
}

/// Remove older `<version>-<hash>` folders; silently skips any folder still locked
/// by an older running helper process.
fn prune_old_versions(base: &Path, keep: &str) {
    let Ok(entries) = std::fs::read_dir(base) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name == keep || matches!(name, "profile" | "agent-profile") {
            continue;
        }
        if entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}
