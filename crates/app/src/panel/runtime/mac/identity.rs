use super::Result;
use crate::language::messages::extensions as says;
use ring::rand::{SecureRandom, SystemRandom};
use security_framework::os::macos::keychain::SecKeychain;
use zeroize::Zeroizing;

const NOT_FOUND: i32 = -25300;

const DUPLICATE: i32 = -25299;
const SERVICE: &str = "yori.app.panels.v2";

#[cfg(test)]
mod tests;

pub(in crate::panel::runtime) fn key(account: &str, existing: bool) -> Result<Zeroizing<Vec<u8>>> {
    let keychain = SecKeychain::default().map_err(|_| says::keychain())?;
    key_in(&keychain, account, existing)
}

fn key_in(keychain: &SecKeychain, account: &str, existing: bool) -> Result<Zeroizing<Vec<u8>>> {
    // Use the local default keychain with add-only creation. Another
    // profile can race first use, but cannot replace the winner's key.
    let read = || keychain.find_generic_password(SERVICE, account).map(|(bytes, _)| Zeroizing::new(bytes.to_vec()));
    match read() {
        Ok(key) => return Ok(key),
        Err(error) if error.code() != NOT_FOUND => return Err(says::keychain()),
        Err(_) if existing => return Err(says::no_key()),
        Err(_) => {}
    }
    let mut secret = Zeroizing::new(vec![0; 32]);
    SystemRandom::new().fill(&mut secret).map_err(|_| says::keychain())?;
    match keychain.add_generic_password(SERVICE, account, &secret) {
        Ok(()) => Ok(secret),
        Err(error) if error.code() == DUPLICATE => read().map_err(|_| says::keychain()),
        Err(_) => Err(says::keychain()),
    }
}
