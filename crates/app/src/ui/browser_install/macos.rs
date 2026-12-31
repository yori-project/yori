//! macOS Apple Silicon `YoriBrowser.app` bundle discovery and assembly (T10h.8).

use super::{download_verified_archive, fetch_verified_manifest, record_manifest};
use crate::model::browser::BrowserInstallProgress;
use crate::model::browser::manifest::{BrowserManifest, file_sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Locate an up-to-date `YoriBrowser.app` binary under `app_home/browser/`.
pub(super) fn find_helper_bin(app_home: &Path) -> Option<PathBuf> {
    let base = app_home.join("browser");
    let app = base.join("YoriBrowser.app");
    let bin = app.join("Contents/MacOS/YoriBrowser");
    let fw = app.join("Contents/Frameworks/Chromium Embedded Framework.framework");
    let helper = app.join("Contents/Frameworks/YoriBrowser Helper.app/Contents/MacOS/YoriBrowser Helper");
    if bin.is_file() && fw.is_dir() && helper.is_file() && helper_current(&base) {
        return Some(bin);
    }
    None
}

/// Download (via signed manifest) or reuse CEF, assemble `YoriBrowser.app`, and swap into place.
pub(super) fn install(app_home: &Path, progress: &mut dyn FnMut(BrowserInstallProgress)) -> Result<PathBuf, String> {
    let base = app_home.join("browser");
    std::fs::create_dir_all(&base).map_err(|e| format!("create browser dir: {e}"))?;

    let helper_bin = bundled_helper_bin().ok_or_else(|| {
        "YoriBrowser helper is not bundled with this build; install a release Yori.app or set YORI_BROWSER_BIN."
            .to_string()
    })?;
    let helper_sha = file_sha256(&helper_bin).ok_or_else(|| "could not hash YoriBrowser helper".to_string())?;
    let (fw_src, manifest) = ensure_cef_framework(&base, progress)?;

    progress(BrowserInstallProgress::indeterminate("Assembling YoriBrowser.app bundle…"));
    let staging = base.join("YoriBrowser.app.staging");
    let final_app = base.join("YoriBrowser.app");
    let _ = std::fs::remove_dir_all(&staging);
    assemble_mac_bundle(&staging, &helper_bin, &fw_src)?;

    progress(BrowserInstallProgress::indeterminate("Signing YoriBrowser.app…"));
    run_cmd("codesign", &["--force", "--deep", "--sign", "-", &s(&staging)])?;

    let _ = std::fs::remove_dir_all(&final_app);
    std::fs::rename(&staging, &final_app).map_err(|e| format!("install YoriBrowser.app: {e}"))?;
    let _ = std::fs::write(base.join("helper.sha256"), format!("{helper_sha}\n"));
    if let Some(m) = manifest {
        record_manifest(&base, &m);
    }
    Ok(final_app.join("Contents/MacOS/YoriBrowser"))
}

fn bundled_helper_bin() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.with_file_name(crate::install::BROWSER_HELPER);
    candidate.is_file().then_some(candidate)
}

fn helper_current(base: &Path) -> bool {
    let Some(bundled) = bundled_helper_bin() else {
        return true;
    };
    let Some(expected) = file_sha256(&bundled) else {
        return true;
    };
    let stamp = std::fs::read_to_string(base.join("helper.sha256")).ok();
    stamp.as_deref().map(str::trim).is_some_and(|got| got.eq_ignore_ascii_case(&expected))
}

fn ensure_cef_framework(
    base: &Path,
    progress: &mut dyn FnMut(BrowserInstallProgress),
) -> Result<(PathBuf, Option<BrowserManifest>), String> {
    let existing = [
        base.join("YoriBrowser.app/Contents/Frameworks/Chromium Embedded Framework.framework"),
        base.join("cef-cache/Release/Chromium Embedded Framework.framework"),
    ];
    let installed_version = std::fs::read_to_string(base.join("manifest.version")).ok();

    let manifest = fetch_verified_manifest(base, progress)?;
    if let Some(fw) = existing.into_iter().find(|p| p.is_dir())
        && installed_version.as_deref().map(str::trim) == Some(manifest.version.as_str())
    {
        progress(BrowserInstallProgress::indeterminate("Reusing verified Chromium framework…"));
        return Ok((fw, Some(manifest)));
    }

    let archive = manifest
        .current_platform()
        .ok_or_else(|| "signed browser manifest has no entry for macOS Apple Silicon".to_string())?;
    let tar_path = base.join("cef_runtime.tar.xz");
    download_verified_archive(archive, &tar_path, progress)?;

    let cache = base.join("cef-cache");
    progress(BrowserInstallProgress::indeterminate("Extracting Chromium framework…"));
    let _ = std::fs::remove_dir_all(&cache);
    std::fs::create_dir_all(&cache).map_err(|e| format!("create cef-cache: {e}"))?;
    run_cmd("tar", &["-xJf", &s(&tar_path), "-C", &s(&cache), "--strip-components=1"])?;
    let _ = std::fs::remove_file(&tar_path);

    let fw = cache.join("Release/Chromium Embedded Framework.framework");
    if fw.is_dir() {
        Ok((fw, Some(manifest)))
    } else {
        Err("CEF archive missing Chromium Embedded Framework.framework".into())
    }
}

fn assemble_mac_bundle(app: &Path, helper_bin: &Path, fw_src: &Path) -> Result<(), String> {
    let macos = app.join("Contents/MacOS");
    let fws = app.join("Contents/Frameworks");
    let res = app.join("Contents/Resources");
    for d in [&macos, &fws, &res] {
        std::fs::create_dir_all(d).map_err(|e| format!("mkdir {}: {e}", d.display()))?;
    }
    let main_bin = macos.join("YoriBrowser");
    std::fs::copy(helper_bin, &main_bin).map_err(|e| format!("copy helper: {e}"))?;
    run_cmd("chmod", &["0755", &s(&main_bin)])?;
    std::fs::write(app.join("Contents/Info.plist"), plist("YoriBrowser", "dev.yori.browser"))
        .map_err(|e| format!("write Info.plist: {e}"))?;

    let fw_dst = fws.join("Chromium Embedded Framework.framework");
    if run_cmd("cp", &["-cR", &s(fw_src), &s(&fw_dst)]).is_err() {
        run_cmd("cp", &["-R", &s(fw_src), &s(&fw_dst)])?;
    }

    let helpers = [
        ("YoriBrowser Helper", "dev.yori.browser.helper"),
        ("YoriBrowser Helper (GPU)", "dev.yori.browser.helper.gpu"),
        ("YoriBrowser Helper (Renderer)", "dev.yori.browser.helper.renderer"),
        ("YoriBrowser Helper (Plugin)", "dev.yori.browser.helper.plugin"),
        ("YoriBrowser Helper (Alerts)", "dev.yori.browser.helper.alerts"),
    ];
    for (name, bid) in helpers {
        install_mac_helper(&fws, helper_bin, name, bid)?;
    }
    Ok(())
}

fn install_mac_helper(fws: &Path, helper_bin: &Path, name: &str, bid: &str) -> Result<(), String> {
    let happ = fws.join(format!("{name}.app"));
    let hmac = happ.join("Contents/MacOS");
    let hres = happ.join("Contents/Resources");
    std::fs::create_dir_all(&hmac).map_err(|e| format!("mkdir helper: {e}"))?;
    std::fs::create_dir_all(&hres).map_err(|e| format!("mkdir helper res: {e}"))?;
    let dst = hmac.join(name);
    std::fs::copy(helper_bin, &dst).map_err(|e| format!("copy {name}: {e}"))?;
    run_cmd("chmod", &["0755", &s(&dst)])?;
    std::fs::write(happ.join("Contents/Info.plist"), plist(name, bid))
        .map_err(|e| format!("write {name} plist: {e}"))?;
    Ok(())
}

fn plist(exec: &str, id: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\"><dict>\n\
         <key>CFBundleExecutable</key><string>{exec}</string>\n\
         <key>CFBundleIdentifier</key><string>{id}</string>\n\
         <key>CFBundleName</key><string>{exec}</string>\n\
         <key>CFBundlePackageType</key><string>APPL</string>\n\
         <key>CFBundleVersion</key><string>1.0</string>\n\
         <key>LSUIElement</key><true/>\n\
         <key>NSHighResolutionCapable</key><true/>\n\
         </dict></plist>\n"
    )
}

fn run_cmd(prog: &str, args: &[&str]) -> Result<(), String> {
    let out = Command::new(prog).args(args).output().map_err(|e| format!("{prog}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(format!("{prog} failed: {}", err.trim()))
    }
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
