use super::*;
use crate::language::messages::extensions as says;
use crate::panel::runtime::portable::samples::{self, release, seal};
use serde_json::{Value, json};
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
    next.previous = Some(Installed::of(&old));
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
    assert_eq!(metadata(example.to_string().as_bytes()).unwrap().tag_name, "v1.2.3");
    for key in ["draft", "prerelease"] {
        let mut bad = example.clone();
        bad[key] = true.into();
        assert!(metadata(bad.to_string().as_bytes()).is_err());
    }
    assert!(metadata(br#"{"message":"Not Found","status":"404"}"#).is_err());
}
#[test]
fn signatures_bind_the_publisher_and_exact_release() {
    let fixtures: Vec<Envelope> =
        serde_json::from_str(include_str!("../../../../tests/fixtures/packages.json")).unwrap();
    let mut sample = fixtures.into_iter().find(|s| s.payload.contains(package::TARGET)).unwrap();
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

const URL: &str = "https://github.com/example/garden";

fn native(version: &str) -> Value {
    samples::native(version, "aarch64-apple-darwin")
}

/// Answer as GitHub would for one release holding these manifests.
fn published(offered: &[Value], seed: u8, kind: Option<&str>) -> Result<Package> {
    published_to(Source::Signed, offered, seed, kind)
}

fn published_to(source: Source, offered: &[Value], seed: u8, kind: Option<&str>) -> Result<Package> {
    let assets: Vec<_> = offered
        .iter()
        .flat_map(|m| [manifest_name(m["target"].as_str().unwrap()), m["asset"].as_str().unwrap().to_owned()])
        .map(|name| json!({"name":name,"state":"uploaded"}))
        .collect();
    let listing = json!({"tag_name":offered[0]["version"],"draft":false,"prerelease":false,"assets":assets});
    latest(URL, source, kind, |path, _, _| {
        if path.ends_with("/releases/latest") {
            return Ok(listing.to_string().into_bytes());
        }
        let wanted = |m: &&Value| path.ends_with(&manifest_name(m["target"].as_str().unwrap()));
        Ok(seal(offered.iter().find(wanted).unwrap(), seed))
    })
}

#[test]
fn a_portable_release_needs_no_apple_team_and_keeps_its_kind() {
    let portable = published(&[release("v1.0.0")], 47, None).unwrap();
    assert!(portable.portable() && portable.runs_here() && !portable.source.is_fixture());
    let both = [native("v1.0.1"), release("v1.0.1")];
    let update = published(&both, 47, Some(&portable.target)).unwrap();
    assert!(update.portable());
    assert!(compare(&update, Some(&portable)).is_ok());
    assert_eq!(published(&both, 47, None).unwrap().portable(), !cfg!(target_os = "macos"));
    let gone = published(&[native("v1.0.2")], 47, Some(&portable.target));
    let offered = if cfg!(target_os = "macos") { says::kind_changed() } else { says::no_release() };
    assert_eq!(gone.err(), Some(offered));
}

#[test]
fn a_native_release_moves_only_to_its_publishers_newer_portable_one() {
    let old = Package::verified(&seal(&native("v1.0.0"), 47), Source::Signed, None).unwrap();
    let both = [native("v1.0.1"), release("v1.0.1")];
    assert_eq!(chosen(&both, &old), if cfg!(target_os = "macos") { Ok(false) } else { Err(says::not_here()) });
    assert_eq!(chosen(&[release("v1.0.1")], &old), Ok(true));
    let compared = |manifest: &Value, seed| {
        let new = Package::verified(&seal(manifest, seed), Source::Signed, None).unwrap();
        compare(&new, Some(&old))
    };
    assert_eq!(compared(&release("v1.0.1"), 47), Ok(()));
    assert_eq!(compared(&release("v1.0.1"), 48), Err(says::kind_changed()));
    assert_eq!(compared(&release("v1.0.0"), 47), Err(says::kind_changed()));
    let mut renamed = release("v1.0.1");
    renamed["id"] = json!("orchard");
    assert_eq!(compared(&renamed, 47), Err(says::kind_changed()));
}

/// Whether the update found for `old` is a portable one.
fn chosen(offered: &[Value], old: &Package) -> Result<bool> {
    published(offered, 47, Some(&old.target)).map(|new| new.portable())
}

#[test]
fn an_update_needs_the_same_publisher_a_newer_version_and_the_same_kind() {
    let old = published(&[release("v1.2.0")], 47, None).unwrap();
    let refused = |new: Package| compare(&new, Some(&old)).unwrap_err();
    for version in ["v1.1.9", "v0.9.0"] {
        refused(published(&[release(version)], 47, None).unwrap());
    }
    let mut rebuilt = release("v1.2.0");
    rebuilt["digest"] = json!("c".repeat(64));
    refused(published(&[rebuilt], 47, None).unwrap());
    refused(published(&[release("v1.3.0")], 48, None).unwrap());
    let other = Package::verified(&seal(&native("v1.3.0"), 47), Source::Signed, None).unwrap();
    assert_eq!(refused(other), says::kind_changed());
}

#[test]
fn a_bad_chosen_manifest_never_falls_back() {
    let preferred = samples::native("v1.0.0", package::TARGET);
    let mut offered = [preferred, release("v1.0.0")];
    let choose = |offered: &[Value], kind| published_to(Source::Fixture, offered, 47, kind);
    assert!(!choose(&offered, None).unwrap().portable());
    offered[0]["repository"] = json!("https://github.com/example/other");
    assert!(choose(&offered, Some(package::PORTABLE_TARGET)).unwrap().portable());
    assert!(choose(&offered, None).is_err());
}
