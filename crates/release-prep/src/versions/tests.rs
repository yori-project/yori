use super::*;

const BEFORE: &str = r#"
[[package]]
name = "yori-app"
version = "1.0.0"

[[package]]
name = "yori-client"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "old"

[[package]]
name = "yori-relay-protocol"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "independent"

[[package]]
name = "outside"
version = "1.0.0"
dependencies = ["unrelated 2.0.0"]
"#;

#[test]
fn copies_only_version_and_checksum_from_the_registry_resolution() {
    let mut lock = BEFORE.parse::<DocumentMut>().unwrap();
    let updated = BEFORE.replace("1.0.0", "1.0.1").replace("old", "new").replace("2.0.0", "3.0.0");
    let change = Change::new("1.0.0", "1.0.1").unwrap();
    assert_eq!(change.registry_names(&lock).unwrap(), ["yori-client"]);
    change.apply(&mut lock, &updated.parse().unwrap()).unwrap();
    assert_eq!(lock.to_string(), BEFORE.replacen("1.0.0", "1.0.1", 2).replace("old", "new"));
}

#[test]
fn rejects_missing_mismatched_or_duplicate_registry_entries() {
    for wrong in [
        BEFORE.to_owned(),
        BEFORE.replace("1.0.0", "1.0.2"),
        BEFORE.replace("1.0.0", "1.0.1").replace("yori-client", "other"),
        BEFORE.replace("1.0.0", "1.0.1").replace("registry+", "other+"),
        BEFORE.repeat(2).replace("1.0.0", "1.0.1"),
    ] {
        let change = Change::new("1.0.0", "1.0.1").unwrap();
        assert!(change.apply(&mut BEFORE.parse().unwrap(), &wrong.parse().unwrap()).is_err());
    }
}

#[test]
fn accepts_only_newer_stable_numeric_releases() {
    for invalid in ["0.1.0", "1.0.0", "2.0", "v2.0.0", "2.0.0+local", "2.0.0-rc.1"] {
        assert!(Change::new("1.0.0", invalid).is_err());
    }
}

#[test]
fn raises_only_requirements_the_next_release_is_outside() {
    let manifest = r#"
[workspace.dependencies]
yori-client = { version = "0.1.43" }
yori-relay-protocol = { version = "0.1.2" }
outside = "0.1"
"#;
    let raised = |next| {
        let mut manifest = manifest.parse::<DocumentMut>().unwrap();
        let change = Change::new("0.1.50", next).unwrap();
        change.raise_requirements(&mut manifest, &["yori-client", "yori-net"]).unwrap();
        manifest.to_string()
    };
    assert_eq!(raised("0.1.51"), manifest);
    assert_eq!(raised("0.2.0"), manifest.replace("0.1.43", "0.2.0"));
}
