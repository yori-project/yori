//! Offline publisher. No network or app privileges.
#[path = "../src/panel/manifest.rs"]
mod manifest;
#[path = "panel-catalog/notebook.rs"]
mod notebook;
#[path = "../src/panel/runtime/signed.rs"]
mod signed;
#[cfg(test)]
#[path = "panel-catalog/tests.rs"]
mod tests;
use ring::signature::{Ed25519KeyPair, KeyPair};
use signed::{Envelope, LIMIT, RELEASE, pin};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};
use zeroize::Zeroizing;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, path] => inspect_or_seal(cmd, Path::new(path)),
        [cmd, dir, out] if cmd == "stage-notebook" => stage_notebook(Path::new(dir), Path::new(out)),
        _ => Err("expected COMMAND PATH or stage-notebook DIR OUT".into()),
    }
}
fn inspect_or_seal(command: &str, path: &Path) -> Result<()> {
    match command {
        "fingerprint" => println!("{}", release(path)?),
        "check-notebook" => println!("{}", notebook::check(path)?),
        "seal" => return seal(path),
        _ => return Err("expected seal, fingerprint or check-notebook".into()),
    }
    Ok(())
}
fn seal(path: &Path) -> Result<()> {
    let payload = String::from_utf8(read(path)?)?;
    validate(&payload)?;
    let bytes = sign(&key()?, RELEASE, payload)?;
    std::io::stdout().write_all(&bytes)?;
    Ok(())
}
fn stage_notebook(dir: &Path, out: &Path) -> Result<()> {
    let pins = notebook::Pins::parse(
        &std::env::var("NOTEBOOK_PUBLIC_KEY_HEX")?,
        &std::env::var("REGISTRY_PUBLIC_KEY_HEX")?,
        &std::env::var("APPLE_TEAM_ID")?,
    )?;
    println!("{}", notebook::stage(dir, out, &pins, &key()?)?);
    Ok(())
}
fn key() -> Result<Ed25519KeyPair> {
    let mut bytes = Zeroizing::new(Vec::new());
    std::io::stdin().take(33).read_to_end(&mut bytes)?;
    Ed25519KeyPair::from_seed_unchecked(&bytes).map_err(|_| "expected a raw 32-byte seed on stdin".into())
}
fn sign(key: &Ed25519KeyPair, domain: &str, payload: String) -> Result<Vec<u8>> {
    let signature = key.sign(format!("{domain}{payload}").as_bytes()).as_ref().to_vec();
    let bytes = serde_json::to_vec(&Envelope { key: key.public_key().as_ref().try_into()?, payload, signature })?;
    if bytes.len() > LIMIT {
        return Err("artifact too large".into());
    }
    Envelope::verify(&bytes, domain)?;
    Ok(bytes)
}
fn release(path: &Path) -> Result<String> {
    let envelope = Envelope::verify(&read(path)?, RELEASE)?;
    validate(&envelope.payload)?;
    Ok(envelope.fingerprint())
}
fn validate(payload: &str) -> Result<()> {
    let m: manifest::Manifest = serde_json::from_str(payload)?;
    if !payload.starts_with('{') || !m.valid(&m.repository) || !pin(&m.digest) {
        return Err("invalid panel manifest".into());
    }
    Ok(())
}
fn read(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take((LIMIT + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT {
        return Err("artifact too large".into());
    }
    Ok(bytes)
}
