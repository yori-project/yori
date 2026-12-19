use super::*;

#[test]
fn rejects_changed_or_ambiguous_inputs() {
    let checksum = format!("{:x}", Sha256::digest(b"archive"));
    let record = format!(r#"{{"name":"yori-example","vers":"1.2.3","cksum":"{checksum}"}}"#);
    let check = |name, version, index: &str, archive: &[u8]| {
        Package::validate(name, version, index.as_bytes().to_vec(), archive.to_vec()).is_ok()
    };
    assert!(check("yori-example", "1.2.3", &record, b"archive"));
    assert!(!check("yori-example", "1.2.3", &record, b"changed"));
    assert!(!check("yori-example", "1.2.4", &record, b"archive"));
    assert!(!check("yori-other", "1.2.3", &record, b"archive"));
    assert!(!check("yori-example", "1.2.3", &record.repeat(2), b"archive"));
    assert!(!check("yori-example", "1.2.3", "", b"archive"));
}
