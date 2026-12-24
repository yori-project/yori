//! No privilege or executable is supplied by the GitHub metadata.
use super::{
    approval, github, handover,
    signed::{self, LIMIT},
    storage::{
        Directory, Result,
        store::{self, Form, Store},
    },
};
use crate::language::messages::extensions as says;
use crate::{
    panel::{
        Extension, fixture, object,
        package::{self, Installed, Package, Source},
    },
    paths::Paths,
};
use serde::Deserialize;
use std::io::Read;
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
        return Err(says::enter_url());
    }
    let mut p = match installed(url)? {
        Some(mut p) => {
            let installed = p.clone();
            compared_with(&mut p, Some(&installed))?;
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
            compare(wanted, installed.as_ref())?;
            let p = if fixture() { controlled_version(url, Some(&wanted.version))? } else { tagged(url, wanted)? };
            if p.fingerprint != wanted.fingerprint {
                return Err(says::refresh_again());
            }
            p
        }
        Some(wanted) => {
            let old = installed.as_ref().ok_or_else(says::bad_record)?;
            if wanted.fingerprint != old.fingerprint {
                return Err(says::bad_record());
            }
            old.clone()
        }
        None => {
            if fixture() {
                controlled(url)?
            } else {
                latest(url, Source::Signed, installed.as_ref().map(|old| old.target.as_str()), github::get)?
            }
        }
    };
    compare(&p, installed.as_ref())?;
    compared_with(&mut p, installed.as_ref())?;
    approval::review(&mut p);
    if let Some(expected) = choice
        && expected.generation != p.generation
        && p.approval.permitted()
    {
        return Err(says::refresh_again());
    }
    Ok(p)
}
/// Tell the review what is installed and saved now.
pub(super) fn compared_with(package: &mut Package, installed: Option<&Package>) -> Result<()> {
    package.previous = installed.map(Installed::of);
    package.handover = handover::offer(package, installed)?;
    package.encrypted = store::form(package)? == Form::Encrypted;
    Ok(())
}

fn compare(new: &Package, old: Option<&Package>) -> Result<()> {
    if let Some(old) = old
        && new.fingerprint != old.fingerprint
        && !new.replaces(old)
        && !new.moves_from(old)
    {
        if new.portable() != old.portable() {
            return Err(says::kind_changed());
        }
        return Err(says::other_publisher());
    }
    Ok(())
}
fn tagged(url: &str, wanted: &Package) -> Result<Package> {
    let tag = &wanted.version;
    latest(url, Source::Signed, Some(&wanted.target), |path, limit, asset| {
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
    if super::fixture::enabled() {
        return super::fixture::releases();
    }
    let mut fixtures: Vec<Envelope> = serde_json::from_str(include_str!("../../../tests/fixtures/packages.json"))
        .map_err(|_| says::invalid_release())?;
    fixtures.push(
        serde_json::from_str(include_str!("../../../tests/fixtures/releases/update.json"))
            .map_err(|_| says::invalid_release())?,
    );
    Ok(fixtures)
}

#[cfg(feature = "harness")]
fn controlled_version(url: &str, tag: Option<&str>) -> Result<Package> {
    for signed in fixtures()? {
        let m: Manifest = object::parse(signed.payload.as_bytes()).map_err(|_| says::invalid_release())?;
        if m.repository == url
            && Source::Fixture.targets().contains(&m.target.as_str())
            && tag.is_none_or(|v| v == m.version)
        {
            let bytes = serde_json::to_vec(&signed).map_err(|_| says::invalid_release())?;
            let name = format!("yori-panel-{}.json", m.target);
            let metadata = serde_json::json!({
                "id":1,"tag_name":m.version,"draft":false,"prerelease":false,"body":null,"author":{"login":"sample"},
                "assets":[{"name":name,"state":"uploaded","size":bytes.len()},{"name":m.asset,"state":"uploaded"}]
            });
            return latest(url, Source::Fixture, Some(&m.target), |path, _, _| {
                if path.ends_with("/releases/latest") {
                    return Ok(metadata.to_string().into_bytes());
                }
                if path != format!("{url}/releases/download/{}/{}", m.version, name) {
                    return Err(says::invalid_release());
                }
                Ok(bytes.clone())
            });
        }
    }
    Err(says::no_release())
}
#[cfg(not(feature = "harness"))]
fn controlled(_: &str) -> Result<Package> {
    Err(says::invalid_release())
}

#[cfg(not(feature = "harness"))]
fn controlled_version(_: &str, _: Option<&str>) -> Result<Package> {
    Err(says::invalid_release())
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
pub(super) fn installed(url: &str) -> Result<Option<Package>> {
    let index = repository_index(url)?;
    index
        .read("manifest")
        .map_err(|_| says::bad_record())?
        .map(|b| parse(url, &b, source()).map_err(|_| says::bad_record()))
        .transpose()
}
const MAX_INSTALLED: usize = 128;
pub(super) fn inventory() -> Result<(Vec<Package>, bool)> {
    let mut damaged = false;
    let home = Paths::from_env().app_home;
    let mut items = vec![];
    for entry in std::fs::read_dir(home).map_err(|_| says::bad_record())? {
        let entry = entry.map_err(|_| says::bad_record())?;
        let name = entry.file_name();
        let Some(key) = index_key(&name) else { continue };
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
    from_index(&bytes, key).map(Some)
}
fn index_key(folder: &std::ffi::OsStr) -> Option<&str> {
    folder.to_str()?.strip_prefix(prefix()).filter(|key| signed::pin(key))
}
fn from_index(bytes: &[u8], key: &str) -> Result<Package> {
    let p = from_envelope(bytes)?;
    if signed::hash(p.repository.as_bytes()) == key { Ok(p) } else { Err(says::bad_record()) }
}
/// What is installed, by name. A manifest is only ever replaced whole, so
/// this takes no lock, which could make an installation find itself busy.
pub(crate) fn names() -> Vec<Extension> {
    let Ok(folders) = std::fs::read_dir(Paths::from_env().app_home) else { return vec![] };
    let mut found: Vec<_> = folders.flatten().filter_map(|folder| name_in(&folder)).take(MAX_INSTALLED).collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}
fn name_in(folder: &std::fs::DirEntry) -> Option<Extension> {
    let name = folder.file_name();
    let key = index_key(&name)?;
    let mut bytes = vec![];
    std::fs::File::open(folder.path().join("manifest")).ok()?.take(LIMIT as u64).read_to_end(&mut bytes).ok()?;
    let p = from_index(&bytes, key).ok()?;
    Some(Extension { name: p.name.clone(), repository: p.repository.clone() })
}
/// Signed and well formed, though perhaps for another device.
pub(super) fn authentic(bytes: &[u8]) -> Result<Package> {
    Package::verified(bytes, source(), None)
}
pub(super) fn from_envelope(bytes: &[u8]) -> Result<Package> {
    runnable(authentic(bytes)?)
}
fn runnable(package: Package) -> Result<Package> {
    if package.runs_here() { Ok(package) } else { Err(says::not_here()) }
}
pub(super) fn repository_index(url: &str) -> Result<Directory> {
    if !package::repository(url) {
        return Err(says::invalid_release());
    }
    Directory::lock(Paths::from_env().app_home.join(format!("{}{}", prefix(), signed::hash(url.as_bytes()))))
}
pub(in crate::panel) fn clear_index(url: &str) -> Result<()> {
    let _lease = lease(url)?;
    let index = repository_index(url)?;
    if let Some(bytes) = index.read("manifest")?
        && parse(url, &bytes, source()).is_ok()
    {
        return Err(says::refresh_again());
    }
    handover::forget(&index)?;
    index.remove("manifest")
}

fn manifest_name(target: &str) -> String {
    format!("yori-panel-{target}.json")
}

fn latest(
    url: &str,
    source: Source,
    kind: Option<&str>,
    mut get: impl FnMut(&str, u64, bool) -> Result<Vec<u8>>,
) -> Result<Package> {
    let repo = url.strip_prefix("https://github.com/").ok_or_else(says::invalid_release)?;
    let endpoint = format!("https://api.github.com/repos/{repo}/releases/latest");
    let bytes = get(&endpoint, 1024 * 1024, false)?;
    let release = metadata(&bytes)?;
    let target = release.target(kind, &source)?;
    let name = manifest_name(target);
    let path = format!("{url}/releases/download/{}/{}", release.tag_name, name);
    let bytes = get(&path, LIMIT as u64, true)?;
    let package = parse(url, &bytes, source)?;
    if package.target != target || package.version != release.tag_name || !release.has(&package.asset) {
        return Err(says::invalid_release());
    }

    Ok(package)
}

fn metadata(bytes: &[u8]) -> Result<Release> {
    let release: Release = object::parse(bytes).map_err(|_| says::invalid_release())?;
    if release.draft || release.prerelease || !package::version(&release.tag_name) {
        return Err(says::invalid_release());
    }
    Ok(release)
}
impl Release {
    /// Choose once. A later failure never falls back to another kind. An
    /// installed native release moves on only when no native one is offered.
    fn target<'a>(&self, kind: Option<&'a str>, source: &Source) -> Result<&'a str> {
        let offered = |target: &&str| self.has(&manifest_name(target));
        let mut targets = source.targets().iter().copied();
        match kind {
            Some(kind) if offered(&kind) => Ok(kind),
            Some(_) if offered(&package::PORTABLE_TARGET) => Ok(package::PORTABLE_TARGET),
            Some(_) if targets.any(|t| offered(&t)) => Err(says::kind_changed()),
            Some(_) => Err(says::no_release()),
            None => targets.find(offered).ok_or_else(says::no_release),
        }
    }
    fn has(&self, name: &str) -> bool {
        self.assets.iter().filter(|a| a.name == name && a.state == "uploaded").count() == 1
    }
}
fn parse(url: &str, bytes: &[u8], source: Source) -> Result<Package> {
    runnable(Package::verified(bytes, source, Some(url))?)
}

pub(super) fn lease(url: &str) -> Result<Directory> {
    let name = format!("{}lease-{}", prefix(), signed::hash(url.as_bytes()));
    Directory::lock(Paths::from_env().app_home.join(name))
}
pub(super) fn preflight(p: &Package) -> Result<Directory> {
    let lock = lease(&p.repository)?;
    if p.source.is_fixture() && controlled_version(&p.repository, Some(&p.version))?.fingerprint != p.fingerprint {
        return Err(says::invalid_release());
    }
    still_reviewed(p)?;
    Ok(lock)
}
/// Under the lease, so that no other window can change the answer.
pub(super) fn still_reviewed(p: &Package) -> Result<()> {
    let old = installed(&p.repository)?;
    reviewed(p, old.as_ref())?;
    handover::unchanged(p, old.as_ref())
}
fn reviewed(p: &Package, old: Option<&Package>) -> Result<()> {
    if old.map(|m| &m.fingerprint) != p.previous.as_ref().map(|m| &m.fingerprint) {
        return Err(says::review_again());
    }
    compare(p, old)?;
    old.map_or(Ok(()), |old| handover::confirmed(p, old))
}
pub(super) fn activate(p: &Package, store: Option<&Store>) -> Result<Option<Package>> {
    if p.previous.is_none() {
        let (items, damaged) = inventory()?;
        if items.len() >= MAX_INSTALLED || damaged {
            return Err(says::check_installed());
        }
    }
    let dir = repository_index(&p.repository)?;
    let old = dir.read("manifest")?.map(|b| parse(&p.repository, &b, source())).transpose()?;
    reviewed(p, old.as_ref())?;
    if p.installed() {
        return Ok(None);
    }
    let settled = handover::settle(&dir, p, old.as_ref(), store);
    if let Err(why) = settled.and_then(|()| dir.replace("manifest", p.envelope(), 0o600, |_| Ok(()))) {
        // The switch itself can succeed and only its sync fail.
        if dir.read("manifest")?.as_deref() != Some(p.envelope()) {
            handover::put_back(&dir, p, store)?;
            return Err(why);
        }
        eprintln!("yori-app: installed a panel, but the disk did not confirm it");
    }
    Ok(old)
}
pub(super) fn remove(p: &Package) -> Result<()> {
    let dir = repository_index(&p.repository)?;
    let Some(bytes) = dir.read("manifest")? else { return Ok(()) };
    if parse(&p.repository, &bytes, source())?.fingerprint != p.fingerprint {
        return Err(says::review_again());
    }
    handover::forget(&dir)?;
    dir.remove("manifest")
}
#[cfg(test)]
mod tests;
