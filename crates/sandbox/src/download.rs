//! On-demand signed base Linux ARM64 sandbox image installer.
//!
//! Downloads `manifest.json` + `manifest.json.minisig`, authenticates the
//! manifest with Yori's built-in minisign release key BEFORE downloading any
//! payload, verifies each file's exact SHA-256 digest in a private staging
//! directory, and atomically moves the verified files into place.

use crate::image::{
    BaseImageLayout, IMAGE_MANIFEST_FILE, IMAGE_MANIFEST_SIG_FILE, ImageManifest, ImageStatus, MANIFEST_COMMENT_PREFIX,
    create_private_dir, inspect_base_image, sha256_file,
};
use crate::mounts::is_safe_guest_name;
use crate::provider::SandboxError;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;
use ureq::tls::{Certificate, RootCerts, TlsConfig};

/// Default release base URL where signed sandbox base images are published
/// (built and signed by `.github/workflows/sandbox-image.yml`).
pub const DEFAULT_IMAGE_BASE_URL: &str = "https://github.com/yori-project/yori/releases/download/sandbox-image-v1";
/// Optional override base URL for signed sandbox image downloads.
pub const IMAGE_BASE_URL_ENV: &str = "YORI_SANDBOX_IMAGE_URL";

const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_PAYLOAD_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const BODY_TIMEOUT: Duration = Duration::from_secs(30 * 60);

struct VerifiedManifest {
    manifest: ImageManifest,
    raw_manifest: Vec<u8>,
    raw_sig: Vec<u8>,
}

/// Download, authenticate (minisign + SHA-256), and install the Linux ARM64
/// base image into `image_dir`.
pub fn download_signed_image(image_dir: &Path) -> Result<BaseImageLayout, SandboxError> {
    let base = std::env::var(IMAGE_BASE_URL_ENV)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_IMAGE_BASE_URL.to_string());
    let base = base.trim_end_matches('/');
    ensure_safe_image_target(image_dir)?;
    let agent = build_https_agent();
    let verified = fetch_verified_manifest(&agent, base)?;

    let parent = image_dir.parent().unwrap_or(image_dir);
    fs::create_dir_all(parent).map_err(|e| SandboxError::Io(format!("create directory {}: {e}", parent.display())))?;
    let staging = parent.join(format!(".staging-image-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    create_private_dir(&staging)?;

    let res = stage_and_publish(&agent, base, &verified, &staging, image_dir);
    if res.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    res
}

fn ensure_safe_image_target(image_dir: &Path) -> Result<(), SandboxError> {
    if !image_dir.exists() {
        return Ok(());
    }
    if !image_dir.is_dir() {
        return Err(SandboxError::Config(format!("image target {} is not a directory", image_dir.display())));
    }
    let known = [IMAGE_MANIFEST_FILE, IMAGE_MANIFEST_SIG_FILE, "vmlinux", "initrd.img", "rootfs.img"];
    for entry in fs::read_dir(image_dir).map_err(|e| SandboxError::Io(format!("read {}: {e}", image_dir.display())))? {
        let entry = entry.map_err(|e| SandboxError::Io(format!("read {}: {e}", image_dir.display())))?;
        let name = entry.file_name();
        if !known.iter().any(|k| name == *k) {
            return Err(SandboxError::Config(format!(
                "refusing to overwrite custom image directory {} containing unrelated file '{}'",
                image_dir.display(),
                name.to_string_lossy()
            )));
        }
    }
    Ok(())
}

fn fetch_verified_manifest(agent: &ureq::Agent, base: &str) -> Result<VerifiedManifest, SandboxError> {
    let raw_manifest = fetch_bytes(agent, &format!("{base}/{IMAGE_MANIFEST_FILE}"), MAX_MANIFEST_BYTES)?;
    let raw_sig = fetch_bytes(agent, &format!("{base}/{IMAGE_MANIFEST_SIG_FILE}"), MAX_MANIFEST_BYTES)?;
    let sig_text = std::str::from_utf8(&raw_sig)
        .map_err(|_| SandboxError::ImageCorrupt("sandbox manifest signature is not UTF-8".into()))?;

    let key = yori_release::built_in_key()
        .map_err(|e| SandboxError::ImageCorrupt(format!("release signing key unavailable: {e}")))?;
    let comment = yori_release::verify_detached(&key, &raw_manifest, sig_text)
        .map_err(|e| SandboxError::ImageCorrupt(format!("manifest signature check failed: {e}")))?;
    if !comment.starts_with(MANIFEST_COMMENT_PREFIX) {
        return Err(SandboxError::ImageCorrupt("manifest signature has unexpected trusted comment".into()));
    }
    let manifest = parse_and_validate_manifest(&raw_manifest)?;
    Ok(VerifiedManifest { manifest, raw_manifest, raw_sig })
}

fn parse_and_validate_manifest(raw_manifest: &[u8]) -> Result<ImageManifest, SandboxError> {
    let manifest: ImageManifest = serde_json::from_slice(raw_manifest)
        .map_err(|e| SandboxError::ImageCorrupt(format!("invalid signed image manifest: {e}")))?;
    if manifest.arch != "aarch64" {
        return Err(SandboxError::ImageCorrupt(format!("unexpected manifest arch '{}'", manifest.arch)));
    }
    for name in [&manifest.kernel, &manifest.initrd, &manifest.rootfs] {
        if !is_safe_guest_name(name) {
            return Err(SandboxError::ImageCorrupt(format!("unsafe manifest file name '{name}'")));
        }
    }
    Ok(manifest)
}

fn stage_and_publish(
    agent: &ureq::Agent,
    base: &str,
    verified: &VerifiedManifest,
    staging: &Path,
    image_dir: &Path,
) -> Result<BaseImageLayout, SandboxError> {
    let m = &verified.manifest;
    for (name, expected_sha) in
        [(&m.kernel, &m.kernel_sha256), (&m.initrd, &m.initrd_sha256), (&m.rootfs, &m.rootfs_sha256)]
    {
        download_verified_file(agent, &format!("{base}/{name}"), &staging.join(name), expected_sha)?;
    }
    fs::write(staging.join(IMAGE_MANIFEST_FILE), &verified.raw_manifest)
        .map_err(|e| SandboxError::Io(format!("write manifest: {e}")))?;
    fs::write(staging.join(IMAGE_MANIFEST_SIG_FILE), &verified.raw_sig)
        .map_err(|e| SandboxError::Io(format!("write manifest signature: {e}")))?;
    publish_staging_dir(staging, image_dir)
}

fn download_verified_file(agent: &ureq::Agent, url: &str, dst: &Path, expected_sha: &str) -> Result<(), SandboxError> {
    fetch_to_file(agent, url, dst, MAX_PAYLOAD_BYTES)?;
    let actual = sha256_file(dst).map_err(|e| SandboxError::Io(format!("hash {}: {e}", dst.display())))?;
    if !actual.eq_ignore_ascii_case(expected_sha) {
        return Err(SandboxError::ImageCorrupt(format!(
            "downloaded {} digest mismatch: expected {expected_sha}, got {actual}",
            dst.display()
        )));
    }
    Ok(())
}

fn publish_staging_dir(staging: &Path, image_dir: &Path) -> Result<BaseImageLayout, SandboxError> {
    if image_dir.exists() {
        fs::remove_dir_all(image_dir).map_err(|e| SandboxError::Io(format!("replace existing image dir: {e}")))?;
    }
    fs::rename(staging, image_dir).map_err(|e| SandboxError::Io(format!("publish sandbox image: {e}")))?;
    match inspect_base_image(image_dir) {
        ImageStatus::Ready(layout) => Ok(layout),
        ImageStatus::Missing(msg) => Err(SandboxError::ImageMissing(msg)),
        ImageStatus::Corrupt(msg) => Err(SandboxError::ImageCorrupt(msg)),
    }
}

fn build_https_agent() -> ureq::Agent {
    let roots = rustls_native_certs::load_native_certs();
    let certificates = roots.certs.iter().map(|der| Certificate::from_der(der).to_owned());
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::from(certificates))
        .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .max_redirects(5)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_recv_response(Some(CONNECT_TIMEOUT))
        .timeout_recv_body(Some(BODY_TIMEOUT))
        .build()
        .into()
}

fn fetch_bytes(agent: &ureq::Agent, url: &str, max_bytes: u64) -> Result<Vec<u8>, SandboxError> {
    let mut resp =
        agent.get(url).call().map_err(|e| SandboxError::ImageMissing(format!("download {url} failed: {e}")))?;
    let mut out = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(max_bytes + 1)
        .read_to_end(&mut out)
        .map_err(|e| SandboxError::ImageMissing(format!("read {url}: {e}")))?;
    if out.len() as u64 > max_bytes {
        return Err(SandboxError::ImageCorrupt(format!("{url} exceeded size limit")));
    }
    Ok(out)
}

fn fetch_to_file(agent: &ureq::Agent, url: &str, dest: &Path, max_bytes: u64) -> Result<(), SandboxError> {
    let mut resp =
        agent.get(url).call().map_err(|e| SandboxError::ImageMissing(format!("download {url} failed: {e}")))?;
    let mut out = File::create(dest).map_err(|e| SandboxError::Io(format!("create {}: {e}", dest.display())))?;
    let mut reader = resp.body_mut().as_reader();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = reader.read(&mut buf).map_err(|e| SandboxError::ImageMissing(format!("read {url}: {e}")))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > max_bytes {
            return Err(SandboxError::ImageCorrupt(format!("{url} exceeded size limit")));
        }
        out.write_all(&buf[..n]).map_err(|e| SandboxError::Io(format!("write {}: {e}", dest.display())))?;
    }
    out.sync_all().map_err(|e| SandboxError::Io(format!("sync {}: {e}", dest.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_to_overwrite_non_empty_custom_image_dir_with_unrelated_files() {
        let dir = std::env::temp_dir().join(format!("yori-sb-dl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(ensure_safe_image_target(&dir).is_ok());

        fs::write(dir.join("manifest.json"), b"{}").unwrap();
        assert!(ensure_safe_image_target(&dir).is_ok());

        fs::write(dir.join("my-notes.txt"), b"keep me").unwrap();
        assert!(matches!(ensure_safe_image_target(&dir), Err(SandboxError::Config(_))));
        let _ = fs::remove_dir_all(&dir);
    }
}
