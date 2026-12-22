//! Fixed contract for the protected Notebook job. No guest code is executed.
use super::{Ed25519KeyPair, KeyPair, RELEASE, Result, manifest, sign, signed, validate};
use serde_json::json;
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};
use yori_app::model::icon::{Icon, MAX_PNG_BYTES};

pub(super) const ASSET: &str = "panel-v4-aarch64-apple-darwin";
pub(super) const MANIFEST: &str = "yori-panel-aarch64-apple-darwin.json";
pub(super) const PROBE: &str = "yori-isolation-probe";
const REPO: &str = "https://github.com/yori-project/yori-notebook-plugin";
const README: &str = "README.md";
const NOTES: &str = "RELEASE-NOTES.md";
const SCREEN: &str = "screenshot-1.png";
const VERSION: &str = "version.txt";
const MAX_EXECUTABLE: usize = 2 * 1024 * 1024;

pub(super) struct Pins {
    team: String,
    publisher: [u8; 32],
    authority: [u8; 32],
}

impl Pins {
    pub(super) fn parse(publisher: &str, authority: &str, team: &str) -> Result<Self> {
        let publisher = public_key(publisher)?;
        let authority = public_key(authority)?;
        if publisher == authority || !manifest::team(team) {
            return Err("expected two independent keys and an Apple team".into());
        }
        Ok(Self { publisher, authority, team: team.to_owned() })
    }
}

fn public_key(hex: &str) -> Result<[u8; 32]> {
    if !signed::pin(hex) || hex.bytes().all(|byte| byte == b'0') {
        return Err("expected 32-byte public key in lowercase hex".into());
    }
    let mut key = [0; 32];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16)?;
    }
    Ok(key)
}

pub(super) fn check(input: &Path) -> Result<String> {
    Ok(Candidate::read(input)?.version)
}

pub(super) fn stage(input: &Path, out: &Path, pins: &Pins, key: &Ed25519KeyPair) -> Result<String> {
    if key.public_key().as_ref() != pins.publisher {
        return Err("unexpected Notebook publisher key".into());
    }
    let candidate = Candidate::read(input)?;
    let payload = candidate.payload(&pins.team)?;
    let signed = sign(key, RELEASE, payload)?;
    let fingerprint = signed::Envelope::verify(&signed, RELEASE)?.fingerprint();
    fs::create_dir(out)?;
    candidate.write_notebook(&out.join("notebook"), &signed)?;
    candidate.write_trust(&out.join("app"), pins)?;
    Ok(fingerprint)
}

struct Candidate {
    version: String,
    executable: Vec<u8>,
    probe: Vec<u8>,
    screenshot: Vec<u8>,
    readme: String,
    notes: String,
}

impl Candidate {
    fn read(dir: &Path) -> Result<Self> {
        // All six regular files below must be present. Reject even hidden extras.
        if fs::read_dir(dir)?.count() != 6 {
            return Err("unexpected number of candidate files".into());
        }
        Ok(Self {
            version: version(&dir.join(VERSION))?,
            executable: executable(&dir.join(ASSET))?,
            probe: executable(&dir.join(PROBE))?,
            screenshot: screenshot(&dir.join(SCREEN))?,
            readme: text(&dir.join(README), 16384)?,
            notes: text(&dir.join(NOTES), 4096)?,
        })
    }

    fn payload(&self, team: &str) -> Result<String> {
        let payload = json!({
            "api": manifest::API, "id":"notebook", "name":"Notebook", "repository":REPO,
            "version":self.version, "target":"aarch64-apple-darwin", "asset":ASSET,
            "digest":signed::hash(&self.executable), "team":team, "scopes":["storage","project","selection"]
        })
        .to_string();
        validate(&payload)?;
        Ok(payload)
    }

    fn write_notebook(&self, dir: &Path, signed: &[u8]) -> Result<()> {
        fs::create_dir(dir)?;
        fs::write(dir.join(ASSET), &self.executable)?;
        fs::write(dir.join(MANIFEST), signed)?;
        fs::write(dir.join(README), &self.readme)?;
        fs::write(dir.join(NOTES), &self.notes)?;
        fs::write(dir.join(SCREEN), &self.screenshot)?;
        Ok(())
    }

    fn write_trust(&self, dir: &Path, pins: &Pins) -> Result<()> {
        fs::create_dir(dir)?;
        let probe = json!({"team":pins.team, "probe_digest":signed::hash(&self.probe), "probe":self.probe});
        fs::write(dir.join("probe.json"), serde_json::to_vec(&probe)?)?;
        fs::write(dir.join("approval-key.json"), serde_json::to_vec(&pins.authority)?)?;
        Ok(())
    }
}

fn asset(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > limit as u64 {
        return Err("expected a bounded regular candidate file".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take((limit + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != meta.len() {
        return Err("candidate changed during staging".into());
    }
    Ok(bytes)
}

fn version(path: &Path) -> Result<String> {
    let tag = text(path, 40)?;
    let version = tag.strip_suffix('\n').filter(|v| manifest::version(v)).ok_or("expected version tag and LF")?;
    Ok(version.to_owned())
}

fn screenshot(path: &Path) -> Result<Vec<u8>> {
    let bytes = asset(path, MAX_PNG_BYTES)?;
    Icon::parse(SCREEN, &bytes)?;
    // The registry accepts a narrower set of PNGs than the app can display.
    let mut reader = png::Decoder::new(Cursor::new(&bytes)).read_info()?;
    let info = reader.info();
    if info.animation_control.is_some()
        || info.bit_depth != png::BitDepth::Eight
        || !matches!(info.color_type, png::ColorType::Rgb | png::ColorType::Rgba)
    {
        return Err("expected a static RGB8 or RGBA8 screenshot".into());
    }
    reader.finish()?;
    Ok(bytes)
}

fn executable(path: &Path) -> Result<Vec<u8>> {
    // Screen the thin arm64 Mach-O header. Apple tools verify the full image.
    let bytes = asset(path, MAX_EXECUTABLE)?;
    let magic_and_cpu = [0xcf, 0xfa, 0xed, 0xfe, 0x0c, 0x00, 0x00, 0x01];
    if bytes.len() < 32 || !bytes.starts_with(&magic_and_cpu) || bytes[12..16] != 2u32.to_le_bytes() {
        return Err("expected a thin arm64 executable".into());
    }
    Ok(bytes)
}

fn text(path: &Path, max: usize) -> Result<String> {
    let text = String::from_utf8(asset(path, max)?)?;
    if text.trim().is_empty() || text.chars().any(disallowed) {
        return Err("invalid candidate text".into());
    }
    Ok(text)
}

fn disallowed(c: char) -> bool {
    !matches!(c, '\n' | '\r' | '\t') && (c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
