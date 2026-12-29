//! Progress reporting for on-demand Chromium browser runtime installation.

/// Progress reported while downloading, verifying, and installing the
/// out-of-process Chromium browser runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserInstallProgress {
    /// Human-readable description of the active installation step.
    pub step: String,
    /// Completed download bytes when transferring the runtime archive.
    pub downloaded_bytes: Option<u64>,
    /// Total expected archive bytes from the signed manifest.
    pub total_bytes: Option<u64>,
}

impl BrowserInstallProgress {
    /// Indeterminate step (manifest check, SHA-256 verification, extraction, signing).
    pub fn indeterminate(step: impl Into<String>) -> Self {
        Self { step: step.into(), downloaded_bytes: None, total_bytes: None }
    }

    /// Determinate archive download step with exact byte progress.
    pub fn download(step: impl Into<String>, downloaded_bytes: u64, total_bytes: u64) -> Self {
        Self { step: step.into(), downloaded_bytes: Some(downloaded_bytes), total_bytes: Some(total_bytes) }
    }

    /// Completion fraction in `0.0..=1.0` when transferring a known-size archive.
    pub fn fraction(&self) -> Option<f32> {
        let done = self.downloaded_bytes?;
        let total = self.total_bytes.filter(|&t| t > 0)?;
        Some((done as f64 / total as f64).clamp(0.0, 1.0) as f32)
    }
}
