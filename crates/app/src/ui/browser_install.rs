//! Locating and 1-click installing the out-of-process `YoriBrowser` CEF 156
//! runtime into `<app_home>/browser/` (macOS Apple Silicon) or `/opt/yori-browser/`
//! (Linux).

use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::Command;

#[cfg(target_os = "macos")]
const CEF_MAC_URL: &str = "https://cef-builds.spotifycdn.com/cef_binary_156.0.35%2Bgee5e2fa%2Bchromium-156.0.8078.149_macosarm64_minimal.tar.xz";
#[cfg(target_os = "macos")]
const CEF_MAC_SHA1: &str = "14032aaff696366d738ad54868cb7e52f4c610cb";

/// Locate an installed `YoriBrowser` helper binary ready to run.
pub fn find_helper_bin(app_home: &Path) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("YORI_BROWSER_BIN").map(PathBuf::from)
        && p.is_file()
    {
        return Some(p);
    }
    #[cfg(target_os = "macos")]
    {
        let base = app_home.join("browser");
        let app = base.join("YoriBrowser.app");
        let bin = app.join("Contents/MacOS/YoriBrowser");
        let fw = app.join("Contents/Frameworks/Chromium Embedded Framework.framework");
        let helper = app.join("Contents/Frameworks/YoriBrowser Helper.app/Contents/MacOS/YoriBrowser Helper");
        if bin.is_file() && fw.is_dir() && helper.is_file() && mac_helper_current(&base) {
            return Some(bin);
        }
    }
    #[cfg(target_os = "linux")]
    {
        let _ = app_home;
        let opt = PathBuf::from("/opt/yori-browser/yori-browser");
        if opt.is_file() {
            return Some(opt);
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = app_home;
    None
}

/// True when `YoriBrowser.app` already has the CEF framework installed on
/// macOS, so refreshing an older helper binary only needs to re-bundle the
/// ~100 KB helper from `Yori.app` without re-downloading Chromium.
pub fn has_outdated_helper(app_home: &Path) -> bool {
    if std::env::var_os("YORI_BROWSER_BIN").is_some() {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        let base = app_home.join("browser");
        let fw = base.join("YoriBrowser.app/Contents/Frameworks/Chromium Embedded Framework.framework");
        fw.is_dir() && !mac_helper_current(&base)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app_home;
        false
    }
}

/// Install the sandboxed `YoriBrowser` runtime into `app_home/browser/`.
pub fn install_runtime(app_home: &Path, mut progress: impl FnMut(&str)) -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    {
        install_macos(app_home, &mut progress)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app_home, &mut progress);
        Err("Install /opt/yori-browser/yori-browser with the AppArmor profile on Linux.".into())
    }
}

#[cfg(target_os = "macos")]
fn bundled_helper_bin() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.with_file_name(crate::install::BROWSER_HELPER);
    candidate.is_file().then_some(candidate)
}

#[cfg(target_os = "macos")]
fn mac_helper_current(base: &Path) -> bool {
    let Some(bundled) = bundled_helper_bin() else {
        return true;
    };
    let Some(expected) = file_sha256(&bundled) else {
        return true;
    };
    let stamp = std::fs::read_to_string(base.join("helper.sha256")).ok();
    stamp.as_deref().map(str::trim).is_some_and(|got| got.eq_ignore_ascii_case(&expected))
}

#[cfg(target_os = "macos")]
fn install_macos(app_home: &Path, progress: &mut dyn FnMut(&str)) -> Result<PathBuf, String> {
    let base = app_home.join("browser");
    std::fs::create_dir_all(&base).map_err(|e| format!("create browser dir: {e}"))?;

    let (helper_bin, cleanup_bin) = acquire_mac_helper(&base, progress)?;
    let helper_sha = file_sha256(&helper_bin).ok_or_else(|| "could not hash YoriBrowser helper".to_string())?;
    let fw_src = ensure_cef_framework(&base, progress)?;

    progress("Assembling YoriBrowser.app bundle…");
    let staging = base.join("YoriBrowser.app.staging");
    let final_app = base.join("YoriBrowser.app");
    let _ = std::fs::remove_dir_all(&staging);
    assemble_mac_bundle(&staging, &helper_bin, &fw_src)?;

    progress("Signing YoriBrowser.app…");
    run_cmd("codesign", &["--force", "--deep", "--sign", "-", &s(&staging)])?;

    let _ = std::fs::remove_dir_all(&final_app);
    std::fs::rename(&staging, &final_app).map_err(|e| format!("install YoriBrowser.app: {e}"))?;
    let _ = std::fs::write(base.join("helper.sha256"), format!("{helper_sha}\n"));
    if cleanup_bin {
        let _ = std::fs::remove_file(&helper_bin);
    }
    Ok(final_app.join("Contents/MacOS/YoriBrowser"))
}

#[cfg(target_os = "macos")]
fn acquire_mac_helper(base: &Path, progress: &mut dyn FnMut(&str)) -> Result<(PathBuf, bool), String> {
    if let Some(bundled) = bundled_helper_bin() {
        progress("Using bundled YoriBrowser helper…");
        return Ok((bundled, false));
    }
    if let Ok(url) = std::env::var("YORI_BROWSER_HELPER_URL")
        && !url.trim().is_empty()
    {
        progress("Downloading YoriBrowser helper…");
        let dest = base.join("YoriBrowser.bin");
        run_cmd(
            "curl",
            &[
                "-fsSL",
                "--connect-timeout",
                "20",
                "--speed-time",
                "30",
                "--speed-limit",
                "1024",
                url.trim(),
                "-o",
                &s(&dest),
            ],
        )?;
        if let Ok(expected) = std::env::var("YORI_BROWSER_HELPER_SHA256")
            && !expected.trim().is_empty()
        {
            verify_hash(&dest, "256", expected.trim(), "YoriBrowser helper")?;
        }
        return Ok((dest, true));
    }
    Err("YoriBrowser helper is not bundled with this build; install a release Yori.app or set YORI_BROWSER_BIN.".into())
}

#[cfg(target_os = "macos")]
fn ensure_cef_framework(base: &Path, progress: &mut dyn FnMut(&str)) -> Result<PathBuf, String> {
    let candidates = [
        base.join("YoriBrowser.app/Contents/Frameworks/Chromium Embedded Framework.framework"),
        base.join("cef-cache/Release/Chromium Embedded Framework.framework"),
    ];
    for c in candidates {
        if c.is_dir() {
            progress("Reusing local CEF 156 framework…");
            return Ok(c);
        }
    }
    let cache = base.join("cef-cache");
    let tar_path = base.join("cef_156.tar.xz");
    progress("Downloading Chromium 156 runtime (~140 MB)…");
    run_cmd(
        "curl",
        &[
            "-fsSL",
            "--connect-timeout",
            "20",
            "--speed-time",
            "30",
            "--speed-limit",
            "1024",
            CEF_MAC_URL,
            "-o",
            &s(&tar_path),
        ],
    )?;
    progress("Verifying Chromium 156 checksum…");
    verify_hash(&tar_path, "1", CEF_MAC_SHA1, "CEF 156 archive")?;
    progress("Extracting Chromium 156 framework…");
    let _ = std::fs::remove_dir_all(&cache);
    std::fs::create_dir_all(&cache).map_err(|e| format!("create cef-cache: {e}"))?;
    run_cmd("tar", &["-xJf", &s(&tar_path), "-C", &s(&cache), "--strip-components=1"])?;
    let _ = std::fs::remove_file(&tar_path);
    let fw = cache.join("Release/Chromium Embedded Framework.framework");
    if fw.is_dir() { Ok(fw) } else { Err("CEF archive missing Chromium Embedded Framework.framework".into()) }
}

#[cfg(target_os = "macos")]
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

#[cfg(target_os = "macos")]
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

#[cfg(target_os = "macos")]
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

#[cfg(target_os = "macos")]
fn file_sha256(path: &Path) -> Option<String> {
    let out = Command::new("shasum").args(["-a", "256", &s(path)]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).split_whitespace().next().unwrap_or("").into())
}

#[cfg(target_os = "macos")]
fn verify_hash(path: &Path, algo: &str, expected: &str, label: &str) -> Result<(), String> {
    let out =
        Command::new("shasum").args(["-a", algo, &s(path)]).output().map_err(|e| format!("shasum {label}: {e}"))?;
    if !out.status.success() {
        return Err(format!("shasum failed for {label}"));
    }
    let got = String::from_utf8_lossy(&out.stdout).split_whitespace().next().unwrap_or("").to_string();
    if !got.eq_ignore_ascii_case(expected) {
        return Err(format!("{label} checksum mismatch: got {got}"));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn run_cmd(prog: &str, args: &[&str]) -> Result<(), String> {
    let out = Command::new(prog).args(args).output().map_err(|e| format!("{prog}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(format!("{prog} failed: {}", err.trim()))
    }
}

#[cfg(target_os = "macos")]
fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
