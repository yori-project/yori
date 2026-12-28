//! Signed browser runtime manifest verification and expiry policy (T10h.8, Q5).
//!
//! Pure validation and clock evaluation so every security rule is tested
//! without mocks:
//! - Minisign signature verified against Yori's release key (`yori-browser `
//!   trusted comment prefix prevents cross-file signature substitution).
//! - Monotonic `sequence` rejects replayed older manifests.
//! - Archive verification checks both exact byte `size` and `sha256`.
//! - Expiry warns at `expires_at` and blocks public sites 14 days later while
//!   leaving `localhost` / loopback previews working.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use yori_release::PublicKey;

/// Days between the initial expiry warning and blocking public sites (Q5).
pub const GRACE_DAYS: u64 = 14;
/// Grace window in seconds (14 days).
pub const GRACE_SECONDS: u64 = GRACE_DAYS * 24 * 60 * 60;
/// Required prefix of the minisign trusted comment for browser manifests.
pub const TRUSTED_COMMENT_PREFIX: &str = "yori-browser ";

/// Default release manifest directory URL.
pub const DEFAULT_MANIFEST_BASE_URL: &str = "https://github.com/yori-project/yori/releases/latest/download";

/// Built-in Linux/fallback expiry timestamp when `/opt/yori-browser/expires_at`
/// is absent (updated with each pinned CEF release).
pub const BUILT_IN_EXPIRES_AT: u64 = 1_806_537_600;

/// Platform archive entry inside a signed `browser-manifest.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PlatformArchive {
    /// HTTPS download URL for this platform's pinned CEF archive.
    pub url: String,
    /// Exact archive size in bytes.
    pub size: u64,
    /// Lowercase 64-char hex SHA-256 of the archive.
    pub sha256: String,
}

/// Verified contents of `browser-manifest.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BrowserManifest {
    /// Pinned CEF / Chromium version string (used to version install folders).
    pub version: String,
    /// Strictly non-decreasing manifest sequence number (anti-replay).
    pub sequence: u64,
    /// UTC Unix timestamp when this browser build expires.
    pub expires_at: u64,
    /// macOS Apple Silicon archive entry.
    pub macos_aarch64: Option<PlatformArchive>,
    /// Windows x86_64 archive entry.
    pub windows_x86_64: Option<PlatformArchive>,
}

impl BrowserManifest {
    /// Return the archive entry for the current compile target.
    pub fn current_platform(&self) -> Option<&PlatformArchive> {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            self.macos_aarch64.as_ref()
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
        {
            self.windows_x86_64.as_ref()
        }
        #[cfg(not(any(
            all(target_os = "macos", target_arch = "aarch64"),
            all(target_os = "windows", target_arch = "x86_64")
        )))]
        {
            None
        }
    }
}

/// Expiry status of the installed embedded browser runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExpiryState {
    /// Within the valid window.
    #[default]
    Fresh,
    /// Past `expires_at` but still within the 14-day grace window.
    ExpiredWarning {
        /// Whole days remaining before public sites are blocked (1..=14).
        days_until_block: u64,
    },
    /// Past `expires_at + 14 days`: public sites blocked, local previews allowed.
    PublicBlocked,
}

impl ExpiryState {
    /// Evaluate `expires_at` against `now_secs` (UTC Unix timestamp).
    pub fn evaluate(now_secs: u64, expires_at: u64) -> ExpiryState {
        if expires_at == 0 || now_secs < expires_at {
            return ExpiryState::Fresh;
        }
        let elapsed = now_secs - expires_at;
        if elapsed >= GRACE_SECONDS {
            return ExpiryState::PublicBlocked;
        }
        let remaining = GRACE_SECONDS - elapsed;
        let days = remaining.div_ceil(24 * 60 * 60).clamp(1, GRACE_DAYS);
        ExpiryState::ExpiredWarning { days_until_block: days }
    }

    /// True when public (non-loopback) browsing is blocked.
    pub fn blocks_public(self) -> bool {
        matches!(self, ExpiryState::PublicBlocked)
    }
}

/// Verify a signed `browser-manifest.toml` against `key` and `min_sequence`.
pub fn verify_manifest(
    key: &PublicKey,
    raw: &[u8],
    signature: &str,
    min_sequence: u64,
) -> Result<BrowserManifest, String> {
    let comment = yori_release::verify_detached(key, raw, signature)
        .map_err(|e| format!("browser manifest signature refused: {e}"))?;
    if !comment.starts_with(TRUSTED_COMMENT_PREFIX) {
        return Err(format!("browser manifest has wrong signature kind ({comment:?})"));
    }
    let text = std::str::from_utf8(raw).map_err(|_| "browser manifest is not UTF-8".to_string())?;
    let manifest: BrowserManifest = toml::from_str(text).map_err(|e| format!("browser manifest invalid TOML: {e}"))?;
    if manifest.version.trim().is_empty() {
        return Err("browser manifest is missing version".into());
    }
    if manifest.expires_at == 0 {
        return Err("browser manifest is missing expires_at".into());
    }
    let want_comment = format!("{TRUSTED_COMMENT_PREFIX}{} {}", manifest.version, manifest.sequence);
    if comment.trim() != want_comment {
        return Err(format!("browser manifest signature comment {comment:?} does not match {want_comment:?}"));
    }
    if manifest.sequence < min_sequence {
        return Err(format!(
            "browser manifest sequence {} is older than previously accepted {}",
            manifest.sequence, min_sequence
        ));
    }
    validate_platforms(&manifest)?;
    Ok(manifest)
}

fn validate_platforms(manifest: &BrowserManifest) -> Result<(), String> {
    if let Some(mac) = &manifest.macos_aarch64 {
        validate_archive(mac, "macos_aarch64")?;
    }
    if let Some(win) = &manifest.windows_x86_64 {
        validate_archive(win, "windows_x86_64")?;
    }
    Ok(())
}

fn validate_archive(entry: &PlatformArchive, label: &str) -> Result<(), String> {
    if entry.size == 0 {
        return Err(format!("browser manifest {label} size must be non-zero"));
    }
    if entry.sha256.len() != 64 || !entry.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("browser manifest {label} sha256 is invalid"));
    }
    let url = url::Url::parse(&entry.url).map_err(|e| format!("browser manifest {label} url invalid: {e}"))?;
    let ok_scheme = url.scheme() == "https" || cfg!(any(feature = "harness", test)) && is_local_preview_url(&entry.url);
    if !ok_scheme {
        return Err(format!("browser manifest {label} url must use https"));
    }
    Ok(())
}

/// Stream-hash `path` and require both exact `expected_size` and `expected_sha256`.
pub fn verify_archive_file(path: &Path, expected_size: u64, expected_sha256: &str) -> Result<(), String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("open downloaded archive: {e}"))?;
    let mut hasher = Sha256::new();
    let mut total: u64 = 0;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("read downloaded archive: {e}"))?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        hasher.update(&buf[..n]);
    }
    if total != expected_size {
        return Err(format!(
            "browser archive size mismatch: got {total} bytes, signed manifest expects {expected_size}"
        ));
    }
    let got = hex_lower(&hasher.finalize());
    if !got.eq_ignore_ascii_case(expected_sha256) {
        return Err(format!("browser archive SHA-256 mismatch: got {got}"));
    }
    Ok(())
}

/// SHA-256 hex digest of a file on disk.
pub fn file_sha256(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex_lower(&hasher.finalize()))
}

/// True when `raw` is a local preview URL (`about:blank`, `localhost`,
/// `127.0.0.1`, or `[::1]`) that keeps working even after browser expiry.
pub fn is_local_preview_url(raw: &str) -> bool {
    if raw == "about:blank" {
        return true;
    }
    let Ok(parsed) = url::Url::parse(raw) else { return false };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    parsed.host_str().is_some_and(is_local_host)
}

/// True when `host` names the local machine (`localhost`, `127.0.0.1`, `::1`).
pub fn is_local_host(host: &str) -> bool {
    let clean = host.trim().trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    matches!(clean.as_str(), "localhost" | "127.0.0.1" | "::1")
}

/// Current UTC Unix timestamp in seconds.
pub fn now_unix_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_PUB: &str = "RWT7JYftbZLQmN602AzqU0p0eysx0JxRMTjBfnR5JYMPGqyf2ct5hssH";
    const MANIFEST_SEQ2: &str = concat!(
        "version = \"156.0.35\"\n",
        "sequence = 2\n",
        "expires_at = 1900000000\n\n",
        "[macos_aarch64]\n",
        "url = \"https://example.invalid/cef-mac.tar.xz\"\n",
        "size = 12\n",
        "sha256 = \"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\"\n\n",
        "[windows_x86_64]\n",
        "url = \"https://example.invalid/cef-win.tar.bz2\"\n",
        "size = 12\n",
        "sha256 = \"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\"\n",
    );
    const SIG_SEQ2: &str = concat!(
        "untrusted comment: signature from minisign secret key\n",
        "RUT7JYftbZLQmBFaBH0s/jeI7CiNuQhc0FX7S0P8CzOvcYqbz7fG3Qvi1p4w+R+D+rq0xVwEakmNtcQsLU++F+QOll6JE8OQQAg=\n",
        "trusted comment: yori-browser 156.0.35 2\n",
        "qAVcy4x5HyMO5zTKPVylegWoO1wFjdI/ln8qvpNBb6N/CUrQ+upg6tAOckGl7z+9kX9Box/VSve48o0OusSDDg==\n",
    );
    const MANIFEST_SEQ1: &str = concat!(
        "version = \"156.0.35\"\n",
        "sequence = 1\n",
        "expires_at = 1900000000\n\n",
        "[macos_aarch64]\n",
        "url = \"https://example.invalid/cef-mac.tar.xz\"\n",
        "size = 12\n",
        "sha256 = \"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\"\n\n",
        "[windows_x86_64]\n",
        "url = \"https://example.invalid/cef-win.tar.bz2\"\n",
        "size = 12\n",
        "sha256 = \"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\"\n",
    );
    const SIG_SEQ1: &str = concat!(
        "untrusted comment: signature from minisign secret key\n",
        "RUT7JYftbZLQmFUb4HOokYf3Wv9+FV+Xoj7b05JIl8+hUlNd8mZ83LYyjbQGHinR02QoTr8Zt+4brxqbJYNF0H3attxSxfsLVws=\n",
        "trusted comment: yori-browser 156.0.35 1\n",
        "hE85Dbv+mHmIK/SSncfaD6SrdgGy4vYGTf12hbz7ufNcL+9vP3tQDLFOVTiCpUWjgU2QeKOI+ZojQqLos8AeDQ==\n",
    );
    const SIG_WRONG_KIND: &str = concat!(
        "untrusted comment: signature from minisign secret key\n",
        "RUT7JYftbZLQmBFaBH0s/jeI7CiNuQhc0FX7S0P8CzOvcYqbz7fG3Qvi1p4w+R+D+rq0xVwEakmNtcQsLU++F+QOll6JE8OQQAg=\n",
        "trusted comment: yori 0.2.2 abcdef0\n",
        "bj7p9ThSKw8EBcYsVOvy8Nnt7nXYqWZk2aBCV6LdnuxidtQPiuR57QzS3iU4pXJKJ9pPN+corMZYFn/B92jUCg==\n",
    );

    fn key() -> PublicKey {
        PublicKey::from_base64(TEST_PUB).expect("test public key")
    }

    #[test]
    fn accepts_valid_signed_manifest() {
        let m = verify_manifest(&key(), MANIFEST_SEQ2.as_bytes(), SIG_SEQ2, 1).expect("valid manifest");
        assert_eq!(m.version, "156.0.35");
        assert_eq!(m.sequence, 2);
        assert_eq!(m.expires_at, 1_900_000_000);
    }

    #[test]
    fn rejects_bad_signature_and_tampered_payload() {
        let tampered = MANIFEST_SEQ2.replace("156.0.35", "156.0.36");
        assert!(verify_manifest(&key(), tampered.as_bytes(), SIG_SEQ2, 0).is_err());
        assert!(verify_manifest(&key(), MANIFEST_SEQ2.as_bytes(), "not a sig", 0).is_err());
    }

    #[test]
    fn rejects_wrong_trusted_comment_kind() {
        let err = verify_manifest(&key(), MANIFEST_SEQ2.as_bytes(), SIG_WRONG_KIND, 0).unwrap_err();
        assert!(err.contains("wrong signature kind"), "got: {err}");
    }

    #[test]
    fn rejects_replayed_older_sequence() {
        let err = verify_manifest(&key(), MANIFEST_SEQ1.as_bytes(), SIG_SEQ1, 2).unwrap_err();
        assert!(err.contains("older than previously accepted"), "got: {err}");
    }

    #[test]
    fn archive_verification_checks_size_and_sha256() {
        let dir = std::env::temp_dir().join(format!("yori-manifest-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("sample.bin");
        std::fs::write(&path, b"hello world!").expect("write");
        let sha = file_sha256(&path).expect("hash");

        assert!(verify_archive_file(&path, 12, &sha).is_ok());
        assert!(verify_archive_file(&path, 11, &sha).unwrap_err().contains("size mismatch"));
        assert!(verify_archive_file(&path, 12, &"0".repeat(64)).unwrap_err().contains("SHA-256 mismatch"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn expiry_transitions_at_each_boundary() {
        let exp = 1_800_000_000;
        assert_eq!(ExpiryState::evaluate(exp - 1, exp), ExpiryState::Fresh);
        assert_eq!(ExpiryState::evaluate(exp, exp), ExpiryState::ExpiredWarning { days_until_block: 14 });
        assert_eq!(
            ExpiryState::evaluate(exp + 13 * 86_400 + 1, exp),
            ExpiryState::ExpiredWarning { days_until_block: 1 }
        );
        assert_eq!(ExpiryState::evaluate(exp + GRACE_SECONDS, exp), ExpiryState::PublicBlocked);
        assert!(ExpiryState::PublicBlocked.blocks_public());
    }

    #[test]
    fn local_preview_urls_stay_allowed_while_public_blocked() {
        assert!(is_local_preview_url("about:blank"));
        assert!(is_local_preview_url("http://localhost:3000/app"));
        assert!(is_local_preview_url("http://127.0.0.1:8080/"));
        assert!(is_local_preview_url("http://[::1]:5173/"));
        assert!(!is_local_preview_url("https://example.com/"));
        assert!(!is_local_preview_url("http://169.254.169.254/latest/meta-data/"));
    }
}
