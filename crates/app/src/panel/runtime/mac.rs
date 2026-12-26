//! Verify the independent app probe and the release signer separately.
mod confinement;
mod identity;
mod signature;
pub(crate) mod supervisor;
use super::{
    Sandbox,
    cache::{self, PROBE},
    discovery, github,
    storage::{Directory, Result},
    trust,
};
use crate::panel::package::{Package, Source};
pub(super) use identity::key;
use std::path::{Path, PathBuf};
use supervisor::Supervisor;

type Requests = std::sync::mpsc::Receiver<super::Work>;
pub(super) struct Installed<'a> {
    directory: Directory,
    package: &'a Package,
}
fn verify(package: &Package, path: &Path, team: &str, requests: &Requests) -> Result<()> {
    super::opening(requests)?;
    match package.source {
        Source::Signed => {
            let policy = if package.portable() {
                signature::TicketPolicy::PortableHelper
            } else {
                signature::TicketPolicy::CachedOnly
            };
            signature::check(path, team, policy, requests)
        }
        #[cfg(any(feature = "harness", test))]
        Source::Fixture if crate::panel::fixture() || cfg!(all(test, feature = "harness")) => Ok(()),
        #[cfg(any(feature = "harness", test))]
        Source::Fixture => Err(crate::language::messages::extensions::build_cannot()),
    }
}
fn probe(package: &Package) -> Result<trust::Distribution> {
    #[cfg(feature = "harness")]
    if package.source.is_fixture() {
        return Ok(trust::Distribution {
            team: "SAMPLE1234".into(),
            probe_digest: "599853b3981fbd2121ac4b79847db2f5ac985a2f17f5b47e5e2eb88985247067".into(),
            probe: include_bytes!("../../../tests/fixtures/isolation-aarch64-apple-darwin").to_vec(),
        });
    }
    let _ = package;
    #[cfg(feature = "distributed-panels")]
    return Ok(trust::Distribution {
        team: "SG3UWWGPGQ".into(),
        probe_digest: env!("YORI_PROBE_DIGEST").into(),
        probe: include_bytes!(concat!(env!("OUT_DIR"), "/probe")).to_vec(),
    });
    #[cfg(not(feature = "distributed-panels"))]
    serde_json::from_str(include_str!("../../../panels/probe.json"))
        .map_err(|_| crate::language::messages::extensions::build_cannot())
}
impl<'a> Installed<'a> {
    pub fn open(package: &'a Package, requests: &Requests) -> Result<Self> {
        probe(package)?.verify_probe()?;
        let directory = cache::directory(package)?;
        if package.portable() {
            super::portable::install(&directory, package)?;
            return Ok(Self { directory, package });
        }
        cache::install(
            &directory,
            package.digest.as_str(),
            |_| github::download(package),
            |p| verify(package, p, &package.team, requests),
        )?;
        cache::verified(&directory, package.digest.as_str(), |p| verify(package, p, &package.team, requests))?;

        Ok(Self { directory, package })
    }
    pub fn launch(&self, requests: &Requests) -> Result<Supervisor> {
        super::opening(requests)?;
        let executable = self.verified_executable(requests)?;
        let module =
            self.package.portable().then(|| super::portable::module(&self.directory, self.package)).transpose()?;
        super::approval::guard(self.package, || {
            super::opening(requests)?;
            let supervisor = Supervisor::launch(&executable)?;
            match &module {
                Some(frame) => super::portable::connect(supervisor, frame),
                None => Ok(supervisor),
            }
        })
    }
    fn verified_executable(&self, requests: &Requests) -> Result<PathBuf> {
        let app = probe(self.package)?;
        app.verify_probe()?;
        self.directory.replace(PROBE, &app.probe, 0o500, |p| verify(self.package, p, &app.team, requests))?;
        super::opening(requests)?;
        confinement::prove(&self.directory.path(PROBE))?;
        if self.package.portable() {
            return super::portable::prepare(&self.directory, |p| verify(self.package, p, &app.team, requests));
        }
        cache::verified(&self.directory, self.package.digest.as_str(), |p| {
            verify(self.package, p, &self.package.team, requests)
        })
    }
    pub fn remove(&self) -> Result<()> {
        discovery::remove(self.package)?;
        cache::remove(&self.directory)
    }
}
#[cfg(all(test, feature = "harness"))]
mod tests;
