use super::Result;
use ring::rand::{SecureRandom, SystemRandom};
use security_framework::os::macos::keychain::SecKeychain;
use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const KEY_ERROR: &str = "Cannot access private panel key";
const NOT_FOUND: i32 = -25300;
const REFUSED: &str = "Developer ID or notarisation unavailable";

const DUPLICATE: i32 = -25299;
const SERVICE: &str = "yori.app.panels.v2";

#[cfg(test)]
mod tests;

pub(in crate::panel::runtime) fn key(account: &str, existing: bool) -> Result<Zeroizing<Vec<u8>>> {
    let keychain = SecKeychain::default().map_err(|_| KEY_ERROR)?;
    key_in(&keychain, account, existing)
}

fn key_in(keychain: &SecKeychain, account: &str, existing: bool) -> Result<Zeroizing<Vec<u8>>> {
    // Use the local default keychain with add-only creation. Another
    // profile can race first use, but cannot replace the winner's key.
    let read = || keychain.find_generic_password(SERVICE, account).map(|(bytes, _)| Zeroizing::new(bytes.to_vec()));
    match read() {
        Ok(key) => return Ok(key),
        Err(error) if error.code() != NOT_FOUND => return Err(KEY_ERROR),
        Err(_) if existing => return Err("Saved fields require their original Keychain key"),
        Err(_) => {}
    }
    let mut secret = Zeroizing::new(vec![0; 32]);
    SystemRandom::new().fill(&mut secret).map_err(|_| KEY_ERROR)?;
    match keychain.add_generic_password(SERVICE, account, &secret) {
        Ok(()) => Ok(secret),
        Err(error) if error.code() == DUPLICATE => read().map_err(|_| KEY_ERROR),
        Err(_) => Err(KEY_ERROR),
    }
}

pub(in crate::panel::runtime) fn check_signature(
    path: &Path,
    requirement: &str,
    requests: &super::Requests,
) -> Result<()> {
    let mut child = Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict", "--all-architectures"])
        .arg(requirement)
        .arg(path.canonicalize().map_err(|_| REFUSED)?)
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| REFUSED)?;
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline && super::super::opening(requests).is_ok() {
        match child.try_wait() {
            Ok(Some(status)) => return status.success().then_some(()).ok_or(REFUSED),
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break,
        }
    }
    super::super::terminate(&mut child);
    Err(REFUSED)
}
