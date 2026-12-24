use super::*;
use crate::language::messages::extensions as says;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::os::unix::fs::DirBuilderExt;

fn with_cache(name: &str, test: impl FnOnce(&std::path::Path)) {
    let path = std::env::temp_dir().join(format!("approval-{name}-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    test(&path);
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn only_an_explicit_signed_null_survives_offline_until_replaced() {
    use serde_json::json;
    with_cache("until-replaced", |path| {
        let key = Ed25519KeyPair::from_seed_unchecked(&[15; 32]).unwrap();
        let mut root = Authority { key: key.public_key().as_ref().try_into().unwrap(), now: 11 };
        let id = "a".repeat(64);
        let seal = |policy: &serde_json::Value| {
            let payload = policy.to_string();
            let signature = key.sign(format!("{CATALOG}{payload}").as_bytes()).as_ref().to_vec();
            serde_json::to_vec(&Envelope { key: key.public_key().as_ref().try_into().unwrap(), payload, signature })
                .unwrap()
        };
        let mut policy = json!({"generation":1, "issued":10, "catalog":"b".repeat(64), "approvals":[id], "blocked":[]});
        let dir = Directory::lock(path.into()).unwrap();
        assert!(read(&seal(&policy), &root).is_err());
        for invalid in [json!(10), json!(604811), json!("never")] {
            policy["expires"] = invalid;
            assert!(read(&seal(&policy), &root).is_err());
        }
        policy["expires"] = json!(20);
        let timed = seal(&policy);
        assert_eq!(check(&dir, &root, Some(&timed), &id), Ok(Approval::Approved));
        root.now = 20;
        assert_eq!(check(&dir, &root, None, &id), Ok(Approval::Stale));
        policy["expires"] = json!(null);
        policy["generation"] = json!(2);
        let current = seal(&policy);
        assert_eq!(check(&dir, &root, Some(&current), &id), Ok(Approval::Approved));
        drop(dir);
        root.now = 31_536_000;
        let dir = Directory::lock(path.into()).unwrap();
        assert_eq!(check(&dir, &root, None, &id), Ok(Approval::Offline(true)));
        assert_eq!(check(&dir, &root, Some(&timed), &id), Err(Failure::Untrusted));
        policy["generation"] = json!(3);
        policy["approvals"] = json!([]);
        assert_eq!(check(&dir, &root, Some(&seal(&policy)), &id), Ok(Approval::Unlisted));
        policy["generation"] = json!(4);
        policy["blocked"] = json!([id]);
        assert_eq!(check(&dir, &root, Some(&seal(&policy)), &id), Ok(Approval::Blocked));
        policy["generation"] = json!(5);
        policy["blocked"] = json!([]);
        assert_eq!(check(&dir, &root, Some(&seal(&policy)), &id), Err(Failure::Untrusted));
        assert_eq!(check(&dir, &root, None, &id), Ok(Approval::Blocked));
    });
}

#[test]
fn transport_error_refuses_this_review_but_preserves_the_next_offline_review() {
    with_cache("transport", |path| {
        let dir = Directory::lock(path.into()).unwrap();
        let id = "a".repeat(64);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let key = Ed25519KeyPair::from_seed_unchecked(&[14; 32]).unwrap();
        let root = || Authority { key: key.public_key().as_ref().try_into().unwrap(), now };
        let payload = serde_json::to_string(&List {
            generation: 1,
            issued: now - 60,
            expires: Some(now + 3600),
            approvals: vec![id.clone()],
            blocked: vec![],
            catalog: "b".repeat(64),
        })
        .unwrap();
        let signature = key.sign(format!("{CATALOG}{payload}").as_bytes()).as_ref().to_vec();
        let bytes = serde_json::to_vec(&Envelope { key: root().key, payload, signature }).unwrap();
        refresh_in(&dir, root(), |_| Ok(Some(bytes.clone()))).unwrap();
        drop(dir);
        for error in [says::list_rejected(), says::not_downloaded()] {
            let dir = Directory::lock(path.into()).unwrap();
            let result = refresh_in(&dir, root(), |_| {
                assert_eq!(Directory::lock(path.into()).err(), Some(says::open_elsewhere()));
                assert!(dir.read(REFRESHING).unwrap().is_none());
                Err(error)
            });
            assert_eq!(result.err(), Some(Failure::Unavailable));
            assert!(dir.read(REFRESHING).unwrap().is_none());
            drop(dir);
            let dir = Directory::lock(path.into()).unwrap();
            let policy = refresh_in(&dir, root(), |_| Ok(None)).unwrap().unwrap();
            assert_eq!(policy.classify(&id, ""), Approval::Offline(true));
            assert!(dir.read(REFRESHING).unwrap().is_none());
            assert_eq!(dir.read(CURRENT).unwrap().as_deref(), Some(bytes.as_slice()));
        }
    });
}

fn authority_fixture() -> Authority {
    serde_json::from_str(include_str!("../../../../tests/fixtures/root.json")).unwrap()
}

const EARLIER: &[u8] = include_bytes!("../../../../tests/fixtures/registry/update/approvals.json");
const BLOCK: &[u8] = include_bytes!("../../../../tests/fixtures/registry/blocked/approvals.json");

#[test]
fn offline_and_failed_downloads_leave_an_older_interruption_intact() {
    with_cache("interruption", |path| {
        let dir = Directory::lock(path.into()).unwrap();
        refresh_in(&dir, authority_fixture(), |_| Ok(Some(EARLIER.to_vec()))).unwrap();
        dir.replace(REFRESHING, b"prior", 0o600, |_| Ok(())).unwrap();
        let offline = || refresh_in(&dir, authority_fixture(), |_| Ok(None));
        assert_eq!(offline().err(), Some(Failure::Interrupted));
        assert_eq!(dir.read(REFRESHING).unwrap().unwrap(), b"prior");
        assert_eq!(
            refresh_in(&dir, authority_fixture(), |_| Err(says::list_rejected())).err(),
            Some(Failure::Unavailable)
        );
        assert_eq!(dir.read(REFRESHING).unwrap().unwrap(), b"prior");
        assert_eq!(offline().err(), Some(Failure::Interrupted));
        let policy = refresh_in(&dir, authority_fixture(), |_| Ok(Some(BLOCK.to_vec()))).unwrap().unwrap();
        assert_eq!(policy.classify(&policy.list.blocked[0], ""), Approval::Blocked);
        assert!(dir.read(REFRESHING).unwrap().is_none());
    });
}

#[test]
fn received_policy_stays_guarded_on_signature_failure_rollback_and_candidate_damage() {
    with_cache("received", |path| {
        let dir = Directory::lock(path.into()).unwrap();
        let mut invalid: Envelope = serde_json::from_slice(BLOCK).unwrap();
        invalid.signature[0] ^= 1;
        let invalid = serde_json::to_vec(&invalid).unwrap();
        let receive = |bytes: &[u8]| refresh_in(&dir, authority_fixture(), |_| Ok(Some(bytes.to_vec())));
        let offline = || refresh_in(&dir, authority_fixture(), |_| Ok(None));
        receive(EARLIER).unwrap();
        assert_eq!(receive(&invalid).err(), Some(Failure::Untrusted));
        assert_eq!(offline().err(), Some(Failure::Interrupted));
        let policy = receive(BLOCK).unwrap().unwrap();
        let id = &policy.list.blocked[0];
        assert_eq!(offline().unwrap().unwrap().classify(id, ""), Approval::Blocked);
        assert_eq!(receive(EARLIER).err(), Some(Failure::Untrusted));
        assert_eq!(offline().err(), Some(Failure::Interrupted));
        dir.replace(CANDIDATE, b"damaged", 0o600, |_| Ok(())).unwrap();
        assert_eq!(receive(BLOCK).err(), Some(Failure::Damaged));
        assert_eq!(offline().err(), Some(Failure::Damaged));
        assert!(dir.read(REFRESHING).unwrap().is_some());
        assert_eq!(dir.read(CURRENT).unwrap().unwrap(), BLOCK);
    });
}

#[test]
fn an_unwritable_guard_stops_processing_before_signature_checks() {
    with_cache("guard", |path| {
        let dir = Directory::lock(path.into()).unwrap();
        std::fs::create_dir(dir.path("pending")).unwrap();
        let result = refresh_in(&dir, authority_fixture(), |_| Ok(Some(b"invalid".to_vec())));
        assert_eq!(result.err(), Some(Failure::Unavailable));
        assert!(dir.read(CURRENT).unwrap().is_none());
        assert!(dir.read(CANDIDATE).unwrap().is_none());
    });
}
