//! Compare reviewed local builds with the exact files consumed by the harness.
//! Never execute a file from the export.
#[path = "../src/panel/manifest.rs"]
mod manifest;
#[path = "../src/panel/runtime/signed.rs"]
mod signed;

use signed::{Envelope, RELEASE, hash, pin};
use std::{
    fs,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LINUX: &str = "x86_64-unknown-linux-musl";
const MAC: &str = "aarch64-apple-darwin";
const GUEST: &str = "58d2dbade1d90e397d33c5c022cba7babbec57dc06c1266f8d73dee77f7a3e10";
const PROBE: &str = "8bd01217ec2afa4dbddcbd8bbd2b2e5b1f2a6c48aea948d8b71da5e71f96d23e";

fn main() -> Result<()> {
    let guest = PathBuf::from(std::env::args_os().nth(1).ok_or("expected a reviewed guest build directory")?);
    let app = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = app.join("tests/fixtures");
    let probe = app.join("panels/probe");
    let guest_hash = source(&guest, &["panel-api/Cargo.toml", "panel-api/src", "examples"])?;
    let probe_hash = source(&probe, &[])?;
    println!("guest {guest_hash}\nprobe {probe_hash}");
    if guest_hash != GUEST || probe_hash != PROBE {
        return Err("source or recipe changed".into());
    }
    stubs(&guest.join("target/MacOSX.sdk/usr/lib"))?;
    let mut releases = Vec::new();
    for (name, program) in [("notebook", "yori-notebook-plugin"), ("results", "examples/results")] {
        for target in [LINUX, MAC] {
            let built = guest.join(format!("target/{target}/release/{program}"));
            let release =
                release(&fixtures, &built, &format!("{name}-{target}"), &format!("{name}-v4-{target}"), target)?;
            releases.push(release);
        }
    }
    let array = fs::read(fixtures.join("packages.json"))?;
    if hash(&array) != "1c8e8b1058260fdafafa56ee12dffa3a0a42f9cd9a43865246b99895e1c7fefc" {
        return Err("fixture release identities changed".into());
    }
    let packages: Vec<Envelope> = serde_json::from_slice(&array)?;
    if serde_json::to_vec(&packages)? != serde_json::to_vec(&releases)? {
        return Err("package array differs".into());
    }
    let update = guest.join(format!("target/update/{LINUX}/release/yori-notebook-plugin"));
    let next = release(&fixtures, &update, "update", &format!("notebook-update-{LINUX}"), LINUX)?;
    if next.key != releases[0].key
        || next.fingerprint() != "c199b1f76cd89f35f2e25634d9675045976994c24ef86fa775f40f4ea18c4d42"
    {
        return Err("update publisher or release differs".into());
    }
    for (target, digest) in [
        (LINUX, "5d8f2cbc89d140342dfa8d94ab4dfe12deec3ef5e53fc4300d198de5a792629d"),
        (MAC, "599853b3981fbd2121ac4b79847db2f5ac985a2f17f5b47e5e2eb88985247067"),
    ] {
        let built = probe.join(format!("target/{target}/release/yori-isolation-probe"));
        compare(&fixtures, &built, &format!("isolation-{target}"), digest)?;
    }
    Ok(())
}

fn source(root: &Path, extra: &[&str]) -> Result<String> {
    let mut paths = Vec::new();
    for path in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "justfile", "src"].iter().chain(extra) {
        collect(&root.join(path), &mut paths)?;
    }
    paths.sort();
    let mut manifest = String::new();
    for path in paths {
        let name = path.strip_prefix(root)?.to_str().ok_or("non UTF-8 input")?;
        manifest.push_str(&format!("{} {name:?}\n", hash(&fs::read(&path)?)));
    }
    Ok(hash(manifest.as_bytes()))
}

fn collect(path: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
    let kind = path.symlink_metadata()?.file_type();
    if kind.is_file() {
        paths.push(path.to_owned());
    } else if kind.is_dir() {
        for entry in fs::read_dir(path)? {
            collect(&entry?.path(), paths)?;
        }
    } else {
        return Err("unexpected source file type".into());
    }
    Ok(())
}
fn stubs(dir: &Path) -> Result<()> {
    for name in ["libSystem", "libc", "libm", "libiconv"] {
        let expected = if name == "libiconv" {
            "8384839951776290af5d53ea361e0c01e85d46b82dbaffee8dc2a92aa9fe0428"
        } else {
            "f5d7f7568044397d04a28a96235d5196d1959df4c12300901ec92a1f7fc3045d"
        };
        if hash(&fs::read(dir.join(format!("{name}.tbd")))?) != expected {
            return Err(format!("wrong {name} stub").into());
        }
    }
    Ok(())
}
fn release(fixtures: &Path, built: &Path, name: &str, asset: &str, target: &str) -> Result<Envelope> {
    let bytes = fs::read(fixtures.join(format!("releases/{name}.json")))?;
    let envelope = Envelope::verify(&bytes, RELEASE)?;
    let m: manifest::Manifest = serde_json::from_str(&envelope.payload)?;
    if !m.valid(&m.repository) || m.asset != asset || m.target != target || !pin(&m.digest) {
        return Err("manifest mismatch".into());
    }
    compare(fixtures, built, asset, &m.digest)?;
    println!("{} {}", m.version, envelope.fingerprint());
    Ok(envelope)
}
fn compare(fixtures: &Path, built: &Path, asset: &str, digest: &str) -> Result<()> {
    let bytes = fs::read(built)?;
    if bytes != fs::read(fixtures.join(asset))? || hash(&bytes) != digest {
        return Err(format!("{asset} differs from reviewed build or pin").into());
    }
    println!("{asset} {digest}");
    Ok(())
}
