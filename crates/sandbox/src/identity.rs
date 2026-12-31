//! Host-verified sandbox identity persistence and Yori device-key fingerprint
//! derivation.

use crate::config::{SandboxPaths, atomic_write_private};
use crate::provider::SandboxError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;

const FINGERPRINT_LABEL: &[u8] = b"yori device key fingerprint\0";

/// Host-verified sandbox identity persisted in `YORI_APP_HOME/sandbox/default/state.json`
/// so `yori-app` can apply OSC 52 guardrails and `SandboxOnly` targeting
/// synchronously on startup before the bridge connects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedSandboxIdentity {
    pub fingerprint: String,
    pub public_key: String,
}

/// Persist the host-verified sandbox identity atomically (`0600`).
pub fn save_persisted_identity(paths: &SandboxPaths, identity: &PersistedSandboxIdentity) -> Result<(), SandboxError> {
    let bytes = serde_json::to_vec_pretty(identity).map_err(|e| SandboxError::Io(format!("encode state.json: {e}")))?;
    atomic_write_private(&paths.state_file(), &bytes)
}

/// Load the last host-verified sandbox identity if present.
pub fn load_persisted_identity(paths: &SandboxPaths) -> Option<PersistedSandboxIdentity> {
    let text = fs::read_to_string(paths.state_file()).ok()?;
    let id: PersistedSandboxIdentity = serde_json::from_str(&text).ok()?;
    (!id.fingerprint.is_empty() && !id.public_key.is_empty()).then_some(id)
}

/// Derive Yori's 16-hex-character fingerprint from a 52-character RFC 4648
/// base32 device public key (`yori key`), matching `yori-net::key::fingerprint`.
pub fn derive_key_fingerprint(public_key: &str) -> Result<String, SandboxError> {
    let raw = decode_base32_key(public_key.trim())?;
    let digest = Sha256::new().chain_update(FINGERPRINT_LABEL).chain_update(raw).finalize();
    let mut out = String::with_capacity(16);
    for byte in &digest[..8] {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    Ok(out)
}

fn decode_base32_key(text: &str) -> Result<[u8; 32], SandboxError> {
    if text.len() != 52 {
        return Err(SandboxError::Config("sandbox public key must be 52 base32 characters".into()));
    }
    let mut out = [0u8; 32];
    let mut bit_buf: u32 = 0;
    let mut bits: u8 = 0;
    let mut idx = 0usize;
    for byte in text.bytes() {
        let val = match byte {
            b'a'..=b'z' => byte - b'a',
            b'A'..=b'Z' => byte - b'A',
            b'2'..=b'7' => byte - b'2' + 26,
            _ => return Err(SandboxError::Config("sandbox public key contains non-base32 character".into())),
        };
        bit_buf = (bit_buf << 5) | u32::from(val);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            if idx < out.len() {
                out[idx] = ((bit_buf >> bits) & 0xFF) as u8;
                idx += 1;
            }
        }
    }
    if idx != 32 || (bit_buf & ((1 << bits) - 1)) != 0 {
        return Err(SandboxError::Config("sandbox public key has invalid base32 encoding".into()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_stable_16_hex_fingerprint_and_rejects_bad_keys() {
        let zeros_key = "a".repeat(52);
        let fp = derive_key_fingerprint(&zeros_key).unwrap();
        assert_eq!(fp.len(), 16);
        assert_eq!(fp, derive_key_fingerprint(&zeros_key.to_uppercase()).unwrap());
        assert!(derive_key_fingerprint("not-a-valid-key").is_err());
        assert!(derive_key_fingerprint(&"1".repeat(52)).is_err());
    }
}
