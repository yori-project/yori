//! Signed payloads are exact UTF-8 bytes. Release fingerprints bind the signing key.
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub const RELEASE: &str = "yori-panel-release-v1\n";
pub const LIMIT: usize = 256 * 1024;
const INVALID: &str = "Invalid signature or format";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub key: [u8; 32],
    pub payload: String,
    pub signature: Vec<u8>,
}
pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
pub fn pin(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
impl Envelope {
    pub fn verify(bytes: &[u8], domain: &str) -> Result<Self, &'static str> {
        if bytes.len() > LIMIT || !bytes.starts_with(b"{") {
            return Err(INVALID);
        }
        let envelope: Self = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        let message = format!("{domain}{}", envelope.payload);
        UnparsedPublicKey::new(&ED25519, envelope.key)
            .verify(message.as_bytes(), &envelope.signature)
            .map_err(|_| INVALID)?;
        Ok(envelope)
    }
    pub fn fingerprint(&self) -> String {
        hash(&[self.key.as_slice(), self.payload.as_bytes()].concat())
    }
}
