use super::*;
use crate::notebook::{self, ASSET, MANIFEST, PROBE, Pins};
use std::{fs, path::PathBuf};

fn sample() -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let dir = std::env::temp_dir().join(format!("notebook-package-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::copy(source.join("notebook-v4-aarch64-apple-darwin"), dir.join(ASSET)).unwrap();
    fs::copy(source.join("isolation-aarch64-apple-darwin"), dir.join(PROBE)).unwrap();
    fs::write(dir.join("version.txt"), "v1.2.3\n").unwrap();
    fs::write(dir.join("README.md"), "A sample").unwrap();
    fs::write(dir.join("RELEASE-NOTES.md"), "Release notes\n").unwrap();
    let mut png = png::Encoder::new(File::create_new(dir.join("screenshot-1.png")).unwrap(), 1, 1);
    png.set_color(png::ColorType::Rgb);
    png.write_header().unwrap().write_image_data(&[1, 2, 3]).unwrap();
    dir
}

#[test]
fn stage_final_bytes_and_distinct_approval_key() {
    let publisher = Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap();
    let public: String = publisher.public_key().as_ref().iter().map(|v| format!("{v:02x}")).collect();
    let pins = Pins::parse(&public, &"ab".repeat(32), "SAMPLE1234").unwrap();
    let dir = sample();
    let out = dir.with_extension("output");
    assert!(notebook::stage(&dir, &out, &pins, &Ed25519KeyPair::from_seed_unchecked(&[1; 32]).unwrap()).is_err());
    assert!(!out.exists());
    let fingerprint = notebook::stage(&dir, &out, &pins, &publisher).unwrap();
    let file = out.join("notebook").join(MANIFEST);
    let bytes = fs::read(&file).unwrap();
    assert_eq!(release(&file).unwrap(), fingerprint);
    let signed = Envelope::verify(&bytes, RELEASE).unwrap();
    let manifest: manifest::Manifest = serde_json::from_str(&signed.payload).unwrap();
    assert_eq!(manifest.digest, signed::hash(&fs::read(out.join("notebook").join(ASSET)).unwrap()));
    assert_eq!(manifest.version, "v1.2.3");
    assert_eq!(manifest.scopes.len(), 3);
    let trust = out.join("app");
    let key: [u8; 32] = serde_json::from_slice(&fs::read(trust.join("approval-key.json")).unwrap()).unwrap();
    assert_eq!(key, [0xab; 32]);
    let probe: serde_json::Value = serde_json::from_slice(&fs::read(trust.join("probe.json")).unwrap()).unwrap();
    let binary = fs::read(dir.join(PROBE)).unwrap();
    assert_eq!(probe["team"], "SAMPLE1234");
    assert_eq!(probe["probe_digest"], signed::hash(&binary));
    assert_eq!(probe["probe"], serde_json::json!(binary));
    assert!(notebook::stage(&dir, &out, &pins, &publisher).is_err());
    fs::remove_dir_all(out).unwrap();
    fs::write(dir.join("version.txt"), "v1.2.3\nextra").unwrap();
    assert!(notebook::check(&dir).is_err());
    fs::write(dir.join("version.txt"), "v1.2.3\n").unwrap();
    fs::write(dir.join("README.md"), vec![b'x'; 16385]).unwrap();
    assert!(notebook::check(&dir).is_err());
    fs::write(dir.join("README.md"), "A sample").unwrap();
    assert!(notebook::check(&dir).is_ok());
    std::os::unix::fs::symlink(dir.join(ASSET), dir.join("replacement")).unwrap();
    fs::rename(dir.join("replacement"), dir.join(ASSET)).unwrap();
    assert!(notebook::check(&dir).is_err());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuse_malformed_pins_or_one_key_for_both_roles() {
    let public = "ab".repeat(32);
    for wrong in [&public, &"gg".repeat(32), &"00".repeat(32), &"ab".repeat(31)] {
        assert!(Pins::parse(&public, wrong, "SAMPLE1234").is_err());
    }
    assert!(Pins::parse(&public, &"cd".repeat(32), "bad team").is_err());
}
