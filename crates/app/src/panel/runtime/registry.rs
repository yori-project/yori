//! Public metadata is authenticated in bulk. Never fetch an individual image.
use super::{
    approval::{self, Policy},
    discovery, github,
    signed::{self, Envelope},
    storage::{Directory, Result},
};
use crate::language::{Message, messages::extensions as says};
use crate::{
    model::icon::Icon,
    panel::{
        browser::{Catalog, Entry, Listing},
        fixture,
    },
    paths::Paths,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::{collections::BTreeSet, sync::Arc};
const URL: &str = "https://yori-project.github.io/panels/catalog.json";
const MAX: usize = 2 * 1024 * 1024;
const FILE: &str = "catalog.json";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    official: bool,
    publisher: String,
    description: String,
    release: Envelope,
    readme: String,
    notes: String,
    screenshots: Vec<String>,
}
pub(in crate::panel) fn browse() -> Result<Catalog> {
    let policy = approval::refresh();
    let (mut installed, damaged) = discovery::inventory()?;
    let mut catalog = Catalog::default();
    catalog.status = match policy {
        Ok(Some(policy)) => {
            for p in &mut installed {
                policy.apply(p)
            }
            load(&mut catalog, &policy).unwrap_or_else(Some)
        }
        Ok(None) => Some(crate::panel::package::Approval::Unavailable.label()),
        Err(why) => {
            for package in &mut installed {
                package.approval = why.status();
            }
            Some(why.status().label())
        }
    };
    if damaged {
        catalog.status = Some(says::some_unreadable())
    }
    for package in installed {
        let listing = catalog
            .listed
            .iter()
            .find(|row| row.package.fingerprint == package.fingerprint)
            .and_then(|row| row.listing.clone());
        catalog.installed.push(Entry { package: Arc::new(package), listing })
    }
    Ok(catalog)
}
fn load(catalog: &mut Catalog, policy: &Policy) -> Result<Option<Message>> {
    let home = Paths::from_env().app_home;
    let dir = Directory::lock(home.join(if fixture() { "fixture-catalog" } else { "panel-catalog" }))?;
    let incoming =
        if fixture() { std::fs::read(home.join("test-catalog.json")).ok() } else { github::catalog(URL, MAX)? };
    let mut offline = policy.offline();
    let bytes = match incoming {
        Some(bytes) if signed::hash(&bytes) == policy.catalog() => {
            dir.replace(FILE, &bytes, 0o600, |_| Ok(()))?;
            bytes
        }
        Some(_) => return Err(says::refresh_again()),
        None => {
            offline = true;
            dir.read(FILE)?.ok_or_else(says::no_saved_catalog)?
        }
    };
    catalog.listed = parse(&bytes, policy)?;
    catalog.available = true;
    Ok(if policy.expired() {
        Some(says::list_expired())
    } else if offline {
        Some(says::saved_catalog())
    } else {
        None
    })
}
fn parse(bytes: &[u8], policy: &Policy) -> Result<Vec<Entry>> {
    if bytes.len() > MAX || signed::hash(bytes) != policy.catalog() {
        return Err(says::invalid_catalog());
    }
    let records: Vec<Record> = serde_json::from_slice(bytes).map_err(|_| says::invalid_catalog())?;
    if records.len() > 128 {
        return Err(says::invalid_catalog());
    }
    let mut pixels = 16 * 1024 * 1024;
    let mut ids = BTreeSet::new();
    let mut repos = BTreeSet::new();
    let mut rows = vec![];
    for r in records {
        let mut package = discovery::authentic(&serde_json::to_vec(&r.release).map_err(|_| says::invalid_catalog())?)?;
        if !ids.insert(package.id.clone()) || !repos.insert(package.repository.clone()) {
            return Err(says::invalid_catalog());
        }
        policy.apply(&mut package);
        let listing = Some(Arc::new(r.listing(&mut pixels)?));
        if package.runs_here() {
            rows.push(Entry { package: Arc::new(package), listing });
        }
    }
    Ok(rows)
}
impl Record {
    fn listing(self, pixels: &mut usize) -> Result<Listing> {
        if !(1..=3).contains(&self.screenshots.len()) {
            return Err(says::invalid_catalog());
        }
        for (s, max) in [(&self.publisher, 60), (&self.description, 180)] {
            if !valid(s, max) || !s.bytes().all(|b| b == b' ' || b.is_ascii_graphic()) {
                return Err(says::invalid_catalog());
            }
        }
        if !valid(&self.readme, 16384) || !valid(&self.notes, 4096) {
            return Err(says::invalid_catalog());
        }
        let mut images = vec![];
        for encoded in self.screenshots {
            let bytes = STANDARD.decode(encoded).map_err(|_| says::invalid_catalog())?;
            let dimensions = bytes.get(16..24).ok_or_else(says::invalid_catalog)?;
            let side = |s: &[u8]| u32::from_be_bytes(s.try_into().unwrap()) as usize;
            let area = side(&dimensions[..4]).saturating_mul(side(&dimensions[4..]));
            *pixels = pixels.checked_sub(area).ok_or_else(says::invalid_catalog)?;
            let icon = Icon::parse(&format!("extension-{}.png", signed::hash(&bytes)), &bytes)
                .map_err(|_| says::invalid_catalog())?;
            images.push(icon);
        }
        Ok(Listing {
            publisher: self.publisher,
            description: self.description,
            readme: self.readme,
            notes: self.notes,
            official: self.official,
            images,
        })
    }
}
fn valid(s: &str, max: usize) -> bool {
    !s.trim().is_empty()
        && s.len() <= max
        && s.chars().all(|c| {
            matches!(c, '\n' | '\r' | '\t')
                || (!c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        })
}
