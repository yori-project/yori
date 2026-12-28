//! Locating, verifying, and installing the out-of-process `YoriBrowser` CEF 156
//! runtime across macOS, Windows, and Linux (T10h.6, T10h.7, T10h.8).

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use crate::https;
use crate::model::browser::manifest::{
    BUILT_IN_EXPIRES_AT, BrowserManifest, DEFAULT_MANIFEST_BASE_URL, ExpiryState, PlatformArchive, now_unix_secs,
    verify_archive_file, verify_manifest,
};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use yori_release::PublicKey;

/// True on platforms whose browser runtime downloads on demand (Q4).
pub fn auto_installs_on_demand() -> bool {
    cfg!(any(target_os = "macos", target_os = "windows"))
}

/// Locate an installed `YoriBrowser` helper binary ready to run.
pub fn find_helper_bin(app_home: &Path) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("YORI_BROWSER_BIN").map(PathBuf::from)
        && p.is_file()
    {
        return Some(p);
    }
    #[cfg(target_os = "macos")]
    {
        macos::find_helper_bin(app_home)
    }
    #[cfg(target_os = "windows")]
    {
        windows::find_helper_bin(app_home)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = app_home;
        let opt = PathBuf::from("/opt/yori-browser/yori-browser");
        opt.is_file().then_some(opt)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = app_home;
        None
    }
}

/// Evaluate the installed browser runtime's expiry state (Q5, all platforms).
pub fn browser_expiry(app_home: &Path) -> ExpiryState {
    let now = current_clock_secs();
    let expires_at = read_expires_at(app_home);
    match expires_at {
        Some(ts) => ExpiryState::evaluate(now, ts),
        None => ExpiryState::Fresh,
    }
}

fn read_expires_at(app_home: &Path) -> Option<u64> {
    let local = app_home.join("browser").join("manifest.expires_at");
    if let Ok(text) = std::fs::read_to_string(&local)
        && let Ok(ts) = text.trim().parse::<u64>()
    {
        return Some(ts);
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/opt/yori-browser/expires_at")
            && let Ok(ts) = text.trim().parse::<u64>()
        {
            return Some(ts);
        }
        return Some(BUILT_IN_EXPIRES_AT);
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = BUILT_IN_EXPIRES_AT;
        None
    }
}

fn current_clock_secs() -> u64 {
    #[cfg(any(feature = "harness", test))]
    if let Ok(v) = std::env::var("YORI_BROWSER_NOW")
        && let Ok(ts) = v.trim().parse::<u64>()
    {
        return ts;
    }
    now_unix_secs()
}

/// Install or refresh the sandboxed `YoriBrowser` runtime into `app_home/browser/`.
pub fn install_runtime(app_home: &Path, mut progress: impl FnMut(&str)) -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    {
        macos::install(app_home, &mut progress)
    }
    #[cfg(target_os = "windows")]
    {
        windows::install(app_home, &mut progress)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (app_home, &mut progress);
        Err("Install Yori's Linux package (.deb or .rpm) so /opt/yori-browser/yori-browser is installed.".into())
    }
}

/// Fetch and verify the release-signed `browser-manifest.toml`.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) fn fetch_verified_manifest(base: &Path, progress: &mut dyn FnMut(&str)) -> Result<BrowserManifest, String> {
    progress("Checking signed browser manifest…");
    let key = manifest_public_key()?;
    let base_url = manifest_base_url();
    let manifest_url = format!("{}/browser-manifest.toml", base_url.trim_end_matches('/'));
    let sig_url = format!("{}/browser-manifest.toml.minisig", base_url.trim_end_matches('/'));
    let raw = fetch_bytes(&manifest_url)?;
    let sig_bytes = fetch_bytes(&sig_url)?;
    let sig = String::from_utf8(sig_bytes).map_err(|_| "browser manifest signature is not UTF-8".to_string())?;
    let min_seq =
        std::fs::read_to_string(base.join("manifest.seq")).ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
    verify_manifest(&key, &raw, &sig, min_seq)
}

/// Persist verified manifest metadata after installation completes.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) fn record_manifest(base: &Path, manifest: &BrowserManifest) {
    let _ = std::fs::write(base.join("manifest.seq"), format!("{}\n", manifest.sequence));
    let _ = std::fs::write(base.join("manifest.expires_at"), format!("{}\n", manifest.expires_at));
    let _ = std::fs::write(base.join("manifest.version"), format!("{}\n", manifest.version));
}

/// Download `archive` to `dest`, reporting size/progress, and verify exact size + SHA-256.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) fn download_verified_archive(
    archive: &PlatformArchive,
    dest: &Path,
    progress: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let total_mb = (archive.size as f64) / (1024.0 * 1024.0);
    progress(&format!("Downloading Chromium runtime ({total_mb:.0} MB)…"));
    let agent = https::patient_client(scheme_for(&archive.url));
    let resp = agent.get(&archive.url).call().map_err(|e| format!("download browser runtime: {e}"))?;
    if resp.status().as_u16() != 200 {
        return Err(format!("download browser runtime returned HTTP {}", resp.status().as_u16()));
    }
    let part = dest.with_extension("part");
    stream_to_part(resp.into_body().into_reader(), &part, archive.size, total_mb, progress)?;
    progress("Verifying browser runtime SHA-256…");
    if let Err(err) = verify_archive_file(&part, archive.size, &archive.sha256) {
        let _ = std::fs::remove_file(&part);
        return Err(err);
    }
    std::fs::rename(&part, dest).map_err(|e| format!("finalize downloaded archive: {e}"))
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn stream_to_part(
    mut reader: impl Read,
    part: &Path,
    max_size: u64,
    total_mb: f64,
    progress: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let mut file = std::fs::File::create(part).map_err(|e| format!("create {}: {e}", part.display()))?;
    let mut buf = [0u8; 64 * 1024];
    let (mut downloaded, mut last_reported_mb) = (0u64, 0u64);
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("read browser runtime download: {e}"))?;
        if n == 0 {
            return Ok(());
        }
        downloaded = downloaded.saturating_add(n as u64);
        if downloaded > max_size {
            let _ = std::fs::remove_file(part);
            return Err("browser runtime download exceeded signed manifest size".into());
        }
        file.write_all(&buf[..n]).map_err(|e| format!("write browser runtime download: {e}"))?;
        let mb = downloaded / (1024 * 1024);
        if mb >= last_reported_mb + 2 {
            last_reported_mb = mb;
            progress(&format!("Downloading Chromium runtime ({mb}/{total_mb:.0} MB)…"));
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let agent = https::client(scheme_for(url));
    let resp = agent.get(url).call().map_err(|e| format!("fetch {url}: {e}"))?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(format!("fetch {url} returned HTTP {status}"));
    }
    let mut out = Vec::new();
    let mut limited = resp.into_body().into_reader().take(256 * 1024);
    limited.read_to_end(&mut out).map_err(|e| format!("read {url}: {e}"))?;
    Ok(out)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn scheme_for(url: &str) -> https::Scheme {
    #[cfg(any(feature = "harness", test))]
    if https::is_this_machine(url) {
        return https::Scheme::PlainToo;
    }
    let _ = url;
    https::Scheme::HttpsOnly
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn manifest_base_url() -> String {
    #[cfg(any(debug_assertions, test, feature = "harness"))]
    if let Ok(v) = std::env::var("YORI_BROWSER_MANIFEST_URL")
        && !v.trim().is_empty()
    {
        return v.trim().to_string();
    }
    DEFAULT_MANIFEST_BASE_URL.to_string()
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn manifest_public_key() -> Result<PublicKey, String> {
    #[cfg(any(debug_assertions, test, feature = "harness"))]
    if let Ok(v) = std::env::var("YORI_BROWSER_MANIFEST_KEY")
        && !v.trim().is_empty()
    {
        return PublicKey::from_base64(v.trim()).map_err(|e| format!("YORI_BROWSER_MANIFEST_KEY invalid: {e}"));
    }
    yori_release::built_in_key().map_err(|e| e.to_string())
}
