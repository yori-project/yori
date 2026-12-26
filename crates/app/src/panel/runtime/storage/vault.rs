//! Encrypted snapshots from before plugin data moved to ordinary files. One
//! that exists is still read and saved here. None is started here any more.
use super::{Directory, Result, Snapshot};
use crate::language::messages::extensions as says;
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use zeroize::Zeroizing;

// The encryption envelope predates the API it now carries.
pub const STATE: &str = "state.v2";
pub(super) const NONCE: usize = aead::NONCE_LEN;

pub struct Vault {
    key: aead::LessSafeKey,
    context: String,
}

impl Vault {
    #[cfg(test)]
    pub fn open(
        dir: &Directory,
        account: &str,
        key: impl FnOnce(bool) -> Result<Zeroizing<Vec<u8>>>,
    ) -> Result<(Self, Snapshot)> {
        let vault = Self::unlock(dir, account, key)?;
        let state = vault.restore(dir)?;
        Ok((vault, state))
    }

    pub(super) fn unlock(
        dir: &Directory,
        account: &str,
        key: impl FnOnce(bool) -> Result<Zeroizing<Vec<u8>>>,
    ) -> Result<Self> {
        let secret = key(dir.read(STATE)?.is_some())?;
        let material = aead::UnboundKey::new(&aead::AES_256_GCM, &secret).map_err(|_| says::saved_unreadable())?;
        Ok(Self { key: aead::LessSafeKey::new(material), context: format!("{account}:panel-v2") })
    }

    pub(super) fn restore(&self, dir: &Directory) -> Result<Snapshot> {
        dir.read(STATE)?.map_or_else(|| Ok(Snapshot::default()), |bytes| self.decrypt(bytes))
    }

    fn decrypt(&self, bytes: Vec<u8>) -> Result<Snapshot> {
        let mut bytes = Zeroizing::new(bytes);
        let (nonce, ciphertext) = bytes.split_at_mut_checked(NONCE).ok_or_else(says::saved_unreadable)?;
        let nonce = aead::Nonce::try_assume_unique_for_key(nonce).map_err(|_| says::saved_unreadable())?;
        let clear = self
            .key
            .open_in_place(nonce, aead::Aad::from(self.context.as_bytes()), ciphertext)
            .map_err(|_| says::saved_unreadable())?;
        crate::panel::object::parse(clear).map_err(|_| says::saved_unreadable())
    }

    pub fn save(&self, dir: &Directory, state: &Snapshot) -> Result<()> {
        self.seal(dir, serde_json::to_vec(state).map_err(|_| says::not_saved())?)
    }
    pub(super) fn seal(&self, dir: &Directory, clear: Vec<u8>) -> Result<()> {
        let mut iv = [0; NONCE];
        SystemRandom::new().fill(&mut iv).map_err(|_| says::not_saved())?;
        let mut buf = Zeroizing::new(clear);
        self.key
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(iv),
                aead::Aad::from(self.context.as_bytes()),
                &mut *buf,
            )
            .map_err(|_| says::not_saved())?;
        let mut bytes = iv.to_vec();
        bytes.extend_from_slice(&buf);
        dir.replace(STATE, &bytes, 0o600, |_| Ok(()))
    }
}
