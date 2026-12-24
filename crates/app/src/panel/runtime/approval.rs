//! One global signed object. The request contains no information about a panel.
mod journal;
#[cfg(test)]
mod refresh_tests;
use super::{
    github,
    signed::{self, Envelope},
    storage::{Directory, Result},
};
use crate::language::messages::extensions as says;
use crate::{
    panel::{
        fixture,
        package::{Approval, Package},
    },
    paths::Paths,
};
use journal::{Failure, accept};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
const URL: &str = "https://yori-project.github.io/panels/approvals.json";
const CURRENT: &str = "accepted.json";
const REFRESHING: &str = "refreshing";

#[derive(Deserialize)]
struct Authority {
    key: [u8; 32],
    now: u64,
}
fn authority() -> Option<Authority> {
    #[cfg(feature = "harness")]
    if fixture() {
        if super::fixture::enabled() {
            return serde_json::from_slice(&super::fixture::root().ok()?).ok();
        }
        return serde_json::from_str(include_str!("../../../tests/fixtures/root.json")).ok();
    }
    #[cfg(feature = "distributed-panels")]
    let encoded = include_str!(concat!(env!("OUT_DIR"), "/authority"));
    #[cfg(not(feature = "distributed-panels"))]
    let encoded = include_str!("../../../panels/approval-key.json");
    let key: Option<[u8; 32]> = serde_json::from_str(encoded).ok()?;
    Some(Authority { key: key?, now: SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() })
}

const CATALOG: &str = "yori-panel-approvals-v1\n";
const CANDIDATE: &str = "candidate";
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct List {
    generation: u64,
    issued: u64,
    // Null is an explicit decision. An omitted field must never imply it.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    expires: Option<u64>,
    approvals: Vec<String>,
    blocked: Vec<String>,
    catalog: String,
}
pub(super) struct Policy {
    list: List,
    now: u64,
    offline: bool,
}
impl Policy {
    pub fn apply(&self, p: &mut Package) {
        p.generation = self.list.generation;
        p.approval = self.classify(&p.fingerprint, &p.digest);
    }
    fn classify(&self, id: &str, digest: &str) -> Approval {
        if self.list.blocked.iter().any(|v| v == id || v == digest) {
            return Approval::Blocked;
        }
        if self.expired() {
            return Approval::Stale;
        }
        let found = self.list.approvals.iter().any(|v| v == id);
        if self.offline {
            Approval::Offline(found)
        } else if found {
            Approval::Approved
        } else {
            Approval::Unlisted
        }
    }
    pub fn expired(&self) -> bool {
        self.now < self.list.issued || self.list.expires.is_some_and(|deadline| self.now >= deadline)
    }
    pub fn catalog(&self) -> &str {
        &self.list.catalog
    }
    pub fn offline(&self) -> bool {
        self.offline
    }
}

fn folder() -> Result<Directory> {
    let name = if fixture() { "fixture-approvals" } else { "panel-approvals" };
    Directory::lock(Paths::from_env().app_home.join(name))
}
pub(super) fn refresh() -> std::result::Result<Option<Policy>, Failure> {
    let Some(root) = authority() else { return Ok(None) };
    refresh_in(&folder()?, root, fetch)
}
fn refresh_in(
    dir: &Directory,
    mut root: Authority,
    fetch: impl FnOnce(&Directory) -> Result<Option<Vec<u8>>>,
) -> std::result::Result<Option<Policy>, Failure> {
    // Repair an authenticated local copy before starting another network transaction.
    accept(dir, &root, None)?;
    let incoming = guarded_fetch(dir, fetch)?;
    if !fixture() {
        root.now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| says::list_rejected())?.as_secs();
    }
    let policy = accept(dir, &root, incoming.as_deref())?;
    if incoming.is_some() {
        dir.remove(REFRESHING)?;
    }
    Ok(policy)
}

fn guarded_fetch(
    dir: &Directory,
    fetch: impl FnOnce(&Directory) -> Result<Option<Vec<u8>>>,
) -> std::result::Result<Option<Vec<u8>>, Failure> {
    let interrupted = dir.read(REFRESHING)?.is_some();
    let incoming = fetch(dir).map_err(|_| Failure::Unavailable)?;
    // A complete response must be guarded before inspection, even if its signature is invalid.
    match (&incoming, interrupted) {
        (None, true) => return Err(Failure::Interrupted),
        (Some(_), false) => dir.replace(REFRESHING, b"1", 0o600, |_| Ok(()))?,
        _ => {}
    }
    Ok(incoming)
}

fn fetch(dir: &Directory) -> Result<Option<Vec<u8>>> {
    #[cfg(feature = "harness")]
    if fixture() {
        let file = Paths::from_env().app_home.join("test-response.json");
        if !file.exists() && dir.read(CURRENT)?.is_none() {
            if super::fixture::enabled() {
                return super::fixture::listed().map(Some);
            }
            return Ok(Some(include_bytes!("../../../tests/fixtures/releases/unlisted.json").to_vec()));
        }
        return Ok(std::fs::read(file).ok());
    }
    let _ = dir;
    github::catalog(URL, signed::LIMIT)
}
pub(super) fn review(package: &mut Package) {
    match refresh() {
        Ok(Some(policy)) => policy.apply(package),
        Ok(None) => package.approval = Approval::Unavailable,
        Err(why) => package.approval = why.status(),
    }
}
pub(super) fn revalidate(p: &Package) -> Result<()> {
    guard(p, || Ok(()))
}
pub(super) fn guard<T>(p: &Package, action: impl FnOnce() -> Result<T>) -> Result<T> {
    let dir = folder().map_err(|why| Failure::from(why).status().label())?;
    if dir.read(REFRESHING)?.is_some() {
        return Err(says::list_interrupted());
    }
    let policy = accept(&dir, &authority().ok_or_else(says::list_rejected)?, None)
        .map_err(|why| why.status().label())?
        .ok_or_else(says::list_rejected)?;
    authorize(p, &policy)?;
    action()
}
fn authorize(p: &Package, policy: &Policy) -> Result<()> {
    unchanged(p.approval, policy.classify(&p.fingerprint, &p.digest))?;
    if policy.list.generation != p.generation {
        return Err(says::review_again());
    }
    Ok(())
}
fn unchanged(decision: Approval, current: Approval) -> Result<()> {
    if decision.permitted() && current.permitted() && decision.approved() == current.approved() {
        Ok(())
    } else {
        Err(says::review_again())
    }
}
fn read(bytes: &[u8], root: &Authority) -> Result<(List, String)> {
    let signed = Envelope::verify(bytes, CATALOG).map_err(|_| says::list_rejected())?;
    if signed.key != root.key || !signed.payload.starts_with('{') {
        return Err(says::list_rejected());
    }
    let list: List = serde_json::from_str(&signed.payload).map_err(|_| says::list_rejected())?;
    validate_list(&list)?;
    Ok((list, signed.fingerprint()))
}
fn validate_list(list: &List) -> Result<()> {
    if list.generation == 0 || !signed::pin(&list.catalog) {
        return Err(says::list_rejected());
    }
    if let Some(deadline) = list.expires {
        const MAX_LEGACY_LIFETIME: u64 = 7 * 24 * 60 * 60;
        if !(1..=MAX_LEGACY_LIFETIME).contains(&deadline.saturating_sub(list.issued)) {
            return Err(says::list_rejected());
        }
    }
    for values in [&list.approvals, &list.blocked] {
        if !values.iter().all(|v| signed::pin(v)) || !values.windows(2).all(|w| w[0] < w[1]) {
            return Err(says::list_rejected());
        }
    }
    if list.approvals.iter().any(|v| list.blocked.binary_search(v).is_ok()) {
        return Err(says::list_rejected());
    }
    Ok(())
}
#[cfg(test)]
fn check(dir: &Directory, root: &Authority, bytes: Option<&[u8]>, id: &str) -> std::result::Result<Approval, Failure> {
    Ok(accept(dir, root, bytes)?.map_or(Approval::Unavailable, |p| p.classify(id, "")))
}
#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    #[test]
    fn installation_rechecks_the_reviewed_badge_locally() {
        assert!(unchanged(Approval::Approved, Approval::Offline(true)).is_ok());
        for status in [Approval::Offline(false), Approval::Invalid, Approval::Unavailable, Approval::Stale] {
            assert!(unchanged(Approval::Approved, status).is_err());
            assert!(unchanged(Approval::Offline(true), status).is_err());
        }
    }
    #[test]
    fn offline_withdrawal_rollback_expiry_and_fork() {
        let path = std::env::temp_dir().join(format!("approval-{}", std::process::id()));
        let dir = Directory::lock(path.clone()).unwrap();
        let key = Ed25519KeyPair::from_seed_unchecked(&[14; 32]).unwrap();
        let mut root = Authority { key: key.public_key().as_ref().try_into().unwrap(), now: 11 };
        let id = "a".repeat(64);
        let seal = |generation, approvals| {
            let payload = serde_json::to_string(&List {
                generation,
                issued: 10,
                expires: Some(20),
                approvals,
                blocked: vec![],
                catalog: "b".repeat(64),
            })
            .unwrap();
            let signature = key.sign(format!("{CATALOG}{payload}").as_bytes()).as_ref().to_vec();
            serde_json::to_vec(&Envelope { key: root.key, payload, signature }).unwrap()
        };
        let first = seal(1, vec![id.clone()]);
        let second = seal(2, vec![]);
        assert_eq!(check(&dir, &root, None, &id).unwrap(), Approval::Unavailable);
        assert_eq!(check(&dir, &root, Some(&first), &id).unwrap(), Approval::Approved);
        drop(dir);
        let dir = Directory::lock(path.clone()).unwrap();
        assert_eq!(check(&dir, &root, None, &id).unwrap(), Approval::Offline(true));
        assert_eq!(check(&dir, &root, Some(&second), &id).unwrap(), Approval::Unlisted);
        assert!(check(&dir, &root, Some(&first), &id).is_err());
        assert!(check(&dir, &root, Some(&seal(2, vec![id.clone()])), &id).is_err());
        assert!(check(&dir, &root, Some(b"{}"), &id).is_err());
        assert_eq!(check(&dir, &root, None, &id).unwrap(), Approval::Offline(false));
        root.now = 20;
        assert_eq!(check(&dir, &root, None, &id).unwrap(), Approval::Stale);
        std::fs::write(dir.path(CURRENT), b"bad").unwrap();
        assert!(check(&dir, &root, Some(&second), &id).is_err());
        std::fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn no_policy_no_execution() {
    for state in [Approval::Invalid, Approval::Stale, Approval::Unavailable] {
        assert!(unchanged(state, state).is_err());
    }
}

#[test]
fn durable_candidate_survives_failed_commit_and_blocks_relabelled_bytes() {
    let path = std::env::temp_dir().join(format!("policy-write-{}", std::process::id()));
    let dir = Directory::lock(path.clone()).unwrap();
    let mut root: Authority = serde_json::from_str(include_str!("../../../tests/fixtures/root.json")).unwrap();
    let blocked = include_bytes!("../../../tests/fixtures/registry/blocked/approvals.json");
    let before = include_bytes!("../../../tests/fixtures/registry/update/approvals.json");
    let (list, _) = read(blocked, &root).unwrap();
    let id = &list.blocked[0];
    let digest = &list.blocked[1];
    assert!(accept(&dir, &root, Some(before)).is_ok());
    dir.replace(CANDIDATE, blocked, 0o600, |_| Ok(())).unwrap();
    std::fs::create_dir(dir.path("pending")).unwrap();
    assert!(accept(&dir, &root, None).is_err());
    drop(dir);
    let dir = Directory::lock(path.clone()).unwrap();
    std::fs::remove_dir(dir.path("pending")).unwrap();
    root.now = list.expires.expect("timed legacy fixture") + 1;
    let policy = accept(&dir, &root, None).unwrap().unwrap();
    assert_eq!(policy.classify(id, ""), Approval::Blocked);
    assert_eq!(policy.classify("different", digest), Approval::Blocked);
    assert!(accept(&dir, &root, Some(before)).is_err());
    assert_eq!(check(&dir, &root, None, id).unwrap(), Approval::Blocked);
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn similar_badge_in_a_new_generation_requires_another_review() {
    let root: Authority = serde_json::from_str(include_str!("../../../tests/fixtures/root.json")).unwrap();
    let (list, _) = read(include_bytes!("../../../tests/fixtures/registry/approved/approvals.json"), &root).unwrap();
    let mut policy = Policy { list, now: root.now, offline: false };
    let mut p = (*crate::panel::package::fixtures()[0]).clone();
    policy.apply(&mut p);
    assert!(authorize(&p, &policy).is_ok());
    policy.list.generation += 1;
    assert!(authorize(&p, &policy).is_err());
    policy.apply(&mut p);
    policy.list.blocked.push(p.digest.clone());
    assert!(authorize(&p, &policy).is_err());
}

#[test]
fn corrupt_candidate_cannot_disappear_on_a_second_read() {
    let path = std::env::temp_dir().join(format!("policy-damage-{}", std::process::id()));
    let dir = Directory::lock(path.clone()).unwrap();
    let root: Authority = serde_json::from_str(include_str!("../../../tests/fixtures/root.json")).unwrap();
    let older = include_bytes!("../../../tests/fixtures/registry/update/approvals.json");
    let blocked = include_bytes!("../../../tests/fixtures/registry/blocked/approvals.json");
    accept(&dir, &root, Some(older)).unwrap();
    dir.replace(CANDIDATE, b"damaged", 0o600, |_| Ok(())).unwrap();
    assert!(accept(&dir, &root, None).is_err());
    assert!(accept(&dir, &root, Some(older)).is_err());
    assert!(accept(&dir, &root, None).is_err());
    dir.replace(CANDIDATE, blocked, 0o600, |_| Ok(())).unwrap();
    let current = accept(&dir, &root, None).unwrap().unwrap();
    let id = &current.list.blocked[0];
    std::fs::write(dir.path(CURRENT), b"damaged").unwrap();
    assert!(accept(&dir, &root, Some(older)).is_err());
    assert_eq!(check(&dir, &root, None, id).unwrap(), Approval::Blocked);
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn policy_damage_needs_independent_matching_evidence() {
    let path = std::env::temp_dir().join(format!("policy-faults-{}", std::process::id()));
    let dir = Directory::lock(path.clone()).unwrap();
    let root: Authority = serde_json::from_str(include_str!("../../../tests/fixtures/root.json")).unwrap();
    let blocked = include_bytes!("../../../tests/fixtures/registry/blocked/approvals.json");
    let older = include_bytes!("../../../tests/fixtures/registry/update/approvals.json");
    let id = &read(blocked, &root).unwrap().0.blocked[0];
    assert_eq!(Failure::from(Directory::lock(path.clone()).err().unwrap()), Failure::Busy);
    assert_eq!(check(&dir, &root, Some(b"bad"), id), Err(Failure::Untrusted));
    assert_eq!(check(&dir, &root, Some(blocked), id), Ok(Approval::Blocked));
    for file in ["decision.json", "decision.sha256"] {
        let saved = dir.read(file).unwrap().unwrap();
        dir.remove(file).unwrap();
        assert_eq!(check(&dir, &root, Some(older), id), Err(Failure::Damaged));
        dir.replace(file, b"bad", 0o600, |_| Ok(())).unwrap();
        assert_eq!(check(&dir, &root, None, id), Err(Failure::Damaged));
        dir.replace(file, &saved, 0o600, |_| Ok(())).unwrap();
    }
    dir.replace(CURRENT, older, 0o600, |_| Ok(())).unwrap();
    assert_eq!(check(&dir, &root, None, id), Err(Failure::Damaged));
    dir.replace(CURRENT, b"bad", 0o600, |_| Ok(())).unwrap();
    dir.replace("decision.json", b"bad", 0o600, |_| Ok(())).unwrap();
    assert_eq!(check(&dir, &root, Some(blocked), id), Err(Failure::Damaged));
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn offline_refresh_reports_repair_and_interruption_separately() {
    let path = std::env::temp_dir().join(format!("policy-refresh-{}", std::process::id()));
    let dir = Directory::lock(path.clone()).unwrap();
    let root = || serde_json::from_str(include_str!("../../../tests/fixtures/root.json")).unwrap();
    let offline = || refresh_in(&dir, root(), |_| Ok(None));
    let blocked = include_bytes!("../../../tests/fixtures/registry/blocked/approvals.json");
    refresh_in(&dir, root(), |_| Ok(Some(blocked.to_vec()))).unwrap();
    dir.replace(CURRENT, b"bad", 0o600, |_| Ok(())).unwrap();
    assert_eq!(offline().err(), Some(Failure::Repaired));
    assert!(offline().unwrap().unwrap().offline());
    dir.replace(REFRESHING, b"1", 0o600, |_| Ok(())).unwrap();
    assert_eq!(offline().err(), Some(Failure::Interrupted));
    dir.replace(CANDIDATE, b"bad", 0o600, |_| Ok(())).unwrap();
    for _ in 0..2 {
        assert_eq!(offline().err(), Some(Failure::Damaged));
    }
    std::fs::remove_dir_all(path).unwrap();
}
