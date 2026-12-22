//! No privilege or executable is supplied by the GitHub metadata.
use super::{
    approval, github,
    signed::{self, LIMIT},
    storage::{Directory, Result},
};
use crate::{
    panel::{
        fixture, object,
        package::{self, INVALID, Package, Source, TARGET},
    },
    paths::Paths,
};
use serde::Deserialize;
#[cfg(any(test, feature = "harness"))]
use {super::signed::Envelope, crate::panel::package::Manifest};

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
}

pub(in crate::panel) fn inspect(url: &str) -> Result<Package> {
    if !package::repository(url) {
        return Err("Enter https://github.com/owner/repo");
    }
    let mut p = match installed(url)? {
        Some(mut p) => {
            p.previous = Some(p.fingerprint.clone());
            p
        }
        None => return inspect_choice(url, None),
    };
    approval::review(&mut p);
    Ok(p)
}

pub(in crate::panel) fn inspect_choice(url: &str, choice: Option<&Package>) -> Result<Package> {
    let installed = installed(url)?;
    let mut p = match choice {
        Some(wanted) if installed.as_ref().is_none_or(|old| old.fingerprint != wanted.fingerprint) => {
            let p =
                if fixture() { controlled_version(url, Some(&wanted.version))? } else { tagged(url, &wanted.version)? };
            if p.fingerprint != wanted.fingerprint {
                return Err("Changed release · refresh Extensions");
            }
            p
        }
        Some(wanted) => {
            let old = installed.as_ref().ok_or(BAD_CACHE)?;
            if wanted.fingerprint != old.fingerprint {
                return Err(BAD_CACHE);
            }
            old.clone()
        }
        None => {
            if fixture() {
                controlled(url)?
            } else {
                latest(url, Source::Signed, github::get)?
            }
        }
    };
    compare(&p, installed.as_ref())?;
    p.previous = installed.map(|old| old.fingerprint);
    approval::review(&mut p);
    if let Some(expected) = choice
        && expected.generation != p.generation
        && p.approval.permitted()
    {
        return Err("Policy changed · refresh Extensions");
    }
    Ok(p)
}
fn compare(new: &Package, old: Option<&Package>) -> Result<()> {
    if let Some(old) = old
        && new.fingerprint != old.fingerprint
        && !new.replaces(old)
    {
        return Err("Wrong publisher, identity or version");
    }
    Ok(())
}
fn tagged(url: &str, tag: &str) -> Result<Package> {
    latest(url, Source::Signed, |path, limit, asset| {
        let path =
            if asset { path.to_string() } else { path.replace("/releases/latest", &format!("/releases/tags/{tag}")) };
        github::get(&path, limit, asset)
    })
}

#[cfg(feature = "harness")]
fn controlled(url: &str) -> Result<Package> {
    controlled_version(url, None)
}
#[cfg(feature = "harness")]
fn fixtures() -> Result<Vec<Envelope>> {
    if super::portable::enabled() {
        return super::portable::releases();
    }
    let mut fixtures: Vec<Envelope> =
        serde_json::from_str(include_str!("../../../tests/fixtures/packages.json")).map_err(|_| INVALID)?;
    fixtures
        .push(serde_json::from_str(include_str!("../../../tests/fixtures/releases/update.json")).map_err(|_| INVALID)?);
    Ok(fixtures)
}

#[cfg(feature = "harness")]
fn controlled_version(url: &str, tag: Option<&str>) -> Result<Package> {
    for signed in fixtures()? {
        let m: Manifest = object::parse(signed.payload.as_bytes()).map_err(|_| INVALID)?;
        if m.repository == url && m.target == target(&Source::Fixture) && tag.is_none_or(|v| v == m.version) {
            let bytes = serde_json::to_vec(&signed).map_err(|_| INVALID)?;
            let name = format!("yori-panel-{}.json", m.target);
            let metadata = serde_json::json!({
                "id":1,"tag_name":m.version,"draft":false,"prerelease":false,"body":null,"author":{"login":"sample"},
                "assets":[{"name":name,"state":"uploaded","size":bytes.len()},{"name":m.asset,"state":"uploaded"}]
            });
            return latest(url, Source::Fixture, |path, _, _| {
                if path.ends_with("/releases/latest") {
                    return Ok(metadata.to_string().into_bytes());
                }
                if path != format!("{url}/releases/download/{}/{}", m.version, name) {
                    return Err(INVALID);
                }
                Ok(bytes.clone())
            });
        }
    }
    Err("No published GitHub release or compatible asset")
}
#[cfg(not(feature = "harness"))]
fn controlled(_: &str) -> Result<Package> {
    Err(INVALID)
}

#[cfg(not(feature = "harness"))]
fn controlled_version(_: &str, _: Option<&str>) -> Result<Package> {
    Err(INVALID)
}
fn prefix() -> &'static str {
    if fixture() { "fixture-index-" } else { "panel-index-" }
}
fn source() -> Source {
    #[cfg(feature = "harness")]
    if fixture() {
        return Source::Fixture;
    }
    Source::Signed
}
fn installed(url: &str) -> Result<Option<Package>> {
    let index = repository_index(url)?;
    index.read("manifest").map_err(|_| BAD_CACHE)?.map(|b| parse(url, &b, source()).map_err(|_| BAD_CACHE)).transpose()
}
const MAX_INSTALLED: usize = 128;
pub(super) fn inventory() -> Result<(Vec<Package>, bool)> {
    let mut damaged = false;
    let home = Paths::from_env().app_home;
    let mut items = vec![];
    for entry in std::fs::read_dir(home).map_err(|_| BAD_CACHE)? {
        let entry = entry.map_err(|_| BAD_CACHE)?;
        let name = entry.file_name();
        let Some(key) = name.to_str().and_then(|s| s.strip_prefix(prefix())).filter(|s| signed::pin(s)) else {
            continue;
        };
        match inventory_item(&entry.path(), key) {
            Ok(Some(p)) if items.len() < MAX_INSTALLED => items.push(p),
            Ok(None) => {}
            _ => damaged = true,
        }
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((items, damaged))
}
fn inventory_item(path: &std::path::Path, key: &str) -> Result<Option<Package>> {
    let dir = Directory::lock(path.to_owned())?;
    let Some(bytes) = dir.read("manifest")? else { return Ok(None) };
    let p = from_envelope(&bytes)?;
    if signed::hash(p.repository.as_bytes()) != key {
        return Err(BAD_CACHE);
    }
    Ok(Some(p))
}
pub(super) fn from_envelope(bytes: &[u8]) -> Result<Package> {
    Package::verified(bytes, source(), None)
}
pub(in crate::panel) const BAD_CACHE: &str = "Cached manifest cannot be verified";
fn repository_index(url: &str) -> Result<Directory> {
    if !package::repository(url) {
        return Err(INVALID);
    }
    Directory::lock(Paths::from_env().app_home.join(format!("{}{}", prefix(), signed::hash(url.as_bytes()))))
}
pub(in crate::panel) fn clear_index(url: &str) -> Result<()> {
    let _lease = lease(url)?;
    let index = repository_index(url)?;
    if let Some(bytes) = index.read("manifest")?
        && parse(url, &bytes, source()).is_ok()
    {
        return Err("Valid install · refresh Extensions");
    }
    index.remove("manifest")
}

fn target(_source: &Source) -> &'static str {
    #[cfg(feature = "harness")]
    if _source.is_fixture() && super::portable::enabled() {
        return package::PORTABLE_TARGET;
    }
    TARGET
}

fn latest(url: &str, source: Source, mut get: impl FnMut(&str, u64, bool) -> Result<Vec<u8>>) -> Result<Package> {
    let repo = url.strip_prefix("https://github.com/").ok_or(INVALID)?;
    let endpoint = format!("https://api.github.com/repos/{repo}/releases/latest");
    let bytes = get(&endpoint, 1024 * 1024, false)?;
    let name = format!("yori-panel-{}.json", target(&source));
    let release = metadata(&bytes, &name)?;
    let path = format!("{url}/releases/download/{}/{}", release.tag_name, name);
    let bytes = get(&path, LIMIT as u64, true)?;
    let package = parse(url, &bytes, source)?;
    if package.version != release.tag_name || !release.has(&package.asset) {
        return Err(INVALID);
    }

    Ok(package)
}

fn metadata(bytes: &[u8], name: &str) -> Result<Release> {
    let release: Release = object::parse(bytes).map_err(|_| INVALID)?;
    if release.draft || release.prerelease || !package::version(&release.tag_name) || !release.has(name) {
        return Err(INVALID);
    }
    Ok(release)
}
impl Release {
    fn has(&self, name: &str) -> bool {
        self.assets.iter().filter(|a| a.name == name && a.state == "uploaded").count() == 1
    }
}
fn parse(url: &str, bytes: &[u8], source: Source) -> Result<Package> {
    Package::verified(bytes, source, Some(url))
}

pub(super) fn lease(url: &str) -> Result<Directory> {
    let name = format!("{}lease-{}", prefix(), signed::hash(url.as_bytes()));
    Directory::lock(Paths::from_env().app_home.join(name))
}
pub(super) fn preflight(p: &Package) -> Result<Directory> {
    let lock = lease(&p.repository)?;
    if p.source.is_fixture() && controlled_version(&p.repository, Some(&p.version))?.fingerprint != p.fingerprint {
        return Err("Unknown fixture");
    }
    reviewed(p, installed(&p.repository)?.as_ref())?;
    Ok(lock)
}
fn reviewed(p: &Package, old: Option<&Package>) -> Result<()> {
    if old.map(|m| &m.fingerprint) != p.previous.as_ref() {
        return Err("Installation changed · review again");
    }
    compare(p, old)
}
pub(super) fn activate(p: &Package) -> Result<Option<Package>> {
    if p.previous.is_none() {
        let (items, damaged) = inventory()?;
        if items.len() >= MAX_INSTALLED || damaged {
            return Err("Check installed extensions before adding another");
        }
    }
    let dir = repository_index(&p.repository)?;
    let old = dir.read("manifest")?.map(|b| parse(&p.repository, &b, source())).transpose()?;
    reviewed(p, old.as_ref())?;
    if p.previous.as_ref() == Some(&p.fingerprint) {
        return Ok(None);
    }
    dir.replace("manifest", p.envelope(), 0o600, |_| Ok(()))?;
    Ok(old)
}
pub(super) fn remove(p: &Package) -> Result<()> {
    let dir = repository_index(&p.repository)?;
    let Some(bytes) = dir.read("manifest")? else { return Ok(()) };
    if parse(&p.repository, &bytes, source())?.fingerprint != p.fingerprint {
        return Err("Installation changed");
    }
    dir.remove("manifest")
}
#[cfg(test)]
mod tests {
    use super::*;
    use signed::RELEASE;
    #[cfg(feature = "harness")]
    #[test]
    fn controlled_metadata_is_pinned_to_fixture_source() {
        for m in package::examples() {
            let selected = controlled(&m.repository).unwrap();
            assert!(selected.source.is_fixture());
            assert!(!selected.envelope().is_empty());
        }
    }
    #[test]
    fn stale_review_cannot_read_a_new_snapshot() {
        let old = package::fixtures().remove(0);
        let mut next = (*old).clone();
        next.previous = Some(old.fingerprint.clone());
        next.fingerprint = "f".repeat(64);
        next.release.version = "v12.1.0".into();
        assert!(reviewed(&next, Some(&old)).is_ok());
        assert!(reviewed(&next, None).is_err());
        assert!(reviewed(&next, Some(&next)).is_err());
        next.release.id.push('x');
        assert!(reviewed(&next, Some(&old)).is_err());
        next.release.id.pop();
        next.identity.push('x');
        assert!(reviewed(&next, Some(&old)).is_err());
        next.identity.pop();
        next.release.version = old.version.clone();
        assert!(reviewed(&next, Some(&old)).is_err());
    }
    #[test]
    fn github_payload_allows_unrelated_fields_but_no_redirect_override() {
        let example = serde_json::json!({"id":17,"tag_name":"v1.2.3","draft":false,"prerelease":false,"author":{"login":"sample"},"name":null,"body":null,"assets":[{"name":"manifest","state":"uploaded","browser_download_url":"https://example.invalid","size":24}]});
        assert_eq!(metadata(example.to_string().as_bytes(), "manifest").unwrap().tag_name, "v1.2.3");
        for key in ["draft", "prerelease"] {
            let mut bad = example.clone();
            bad[key] = true.into();
            assert!(metadata(bad.to_string().as_bytes(), "manifest").is_err());
        }
        assert!(metadata(br#"{"message":"Not Found","status":"404"}"#, "manifest").is_err());
    }
    #[test]
    fn signatures_bind_the_publisher_and_exact_release() {
        let fixtures: Vec<Envelope> =
            serde_json::from_str(include_str!("../../../tests/fixtures/packages.json")).unwrap();
        let mut sample = fixtures.into_iter().find(|s| s.payload.contains(TARGET)).unwrap();
        let m: Manifest = serde_json::from_str(&sample.payload).unwrap();
        let verify = |url: &str, s: &Envelope| parse(url, &serde_json::to_vec(s).unwrap(), Source::Fixture);
        let original = verify(&m.repository, &sample).unwrap();
        assert!(verify("https://github.com/another/repo", &sample).is_err());
        sample.payload.push(' ');
        assert!(verify(&m.repository, &sample).is_err());
        sample.payload.pop();
        use ring::signature::{Ed25519KeyPair, KeyPair};
        let key = Ed25519KeyPair::from_seed_unchecked(&[23; 32]).unwrap();
        sample.key = key.public_key().as_ref().try_into().unwrap();
        sample.signature = key.sign(format!("{RELEASE}{}", sample.payload).as_bytes()).as_ref().to_vec();
        let other = verify(&m.repository, &sample).unwrap();
        assert_ne!(original.identity, other.identity);
        assert_ne!(original.fingerprint, other.fingerprint);
    }
}
