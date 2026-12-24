//! App-owned probe and system signer requirement. No guest-supplied probe.
use super::{github, storage::Result};
use crate::language::messages::extensions as says;
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Distribution {
    pub team: String,
    pub probe_digest: String,
    pub probe: Vec<u8>,
}

impl Distribution {
    pub(super) fn verify_probe(&self) -> Result<()> {
        if !crate::panel::package::team(&self.team) || self.probe.is_empty() {
            return Err(says::build_cannot());
        }
        github::verify(&self.probe, &self.probe_digest)
    }
}
pub(super) fn requirement(team: &str) -> String {
    format!("{} and notarized", developer_id(team))
}

pub(super) fn developer_id(team: &str) -> String {
    format!(
        r#"-R=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = "{}""#,
        team
    )
}

#[test]
fn distribution_requires_a_pinned_probe_and_apple_identity() {
    let mut release = Distribution {
        team: "TEST123456".into(),
        probe: b"abc".to_vec(),
        probe_digest: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
    };
    let rule = requirement(&release.team);
    assert!(rule.contains("TEST123456") && rule.ends_with("and notarized"));
    release.verify_probe().unwrap();
    release.probe[0] ^= 1;
    assert!(release.verify_probe().is_err());
}
