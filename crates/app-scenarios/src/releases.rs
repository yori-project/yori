//! The releases the app's end runs against: every machine runs `yori` as
//! `YORI_BIN` names it, else the latest joint release's (or the one
//! `YORI_DAEMON_RELEASE` names, to run again against what a report says),
//! fetched and checked. Before any run, the run's release host is given what it
//! serves: the release of a released `yori`, whatever named it, with its static
//! Linux build when a scenario reaches a server (a released `yori connect`
//! sends a server that build, from the run's host), and, for a scenario that
//! installs the latest release (S-120), that release, even under a local
//! `yori`.

use std::path::{Path, PathBuf};
use yori_release::Which;
use yori_scenario::fetching::Fetched;
use yori_scenario::runner::Release;
use yori_scenario::{Scenario, ServedReleases, YORI_BIN, reaches_servers, serve_releases, version_of};

/// The variable that names the joint release to run against, in place of
/// the latest.
const DAEMON_RELEASE_VAR: &str = "YORI_DAEMON_RELEASE";

/// The joint release this end runs against: the one
/// [`DAEMON_RELEASE_VAR`] names, else the latest, signed as `yori`'s, of
/// which this system runs its own build.
pub(crate) fn daemon_release() -> Release {
    Release {
        named_by: DAEMON_RELEASE_VAR,
        signed_as: yori_release::Program::Yori,
        file: || yori_release::build_name(std::env::consts::OS, std::env::consts::ARCH),
    }
}

/// Fetch, before any run of `scenarios`, what every run's release host
/// serves, given the run's `yori` (`ready`): a failure runs nothing.
pub(crate) fn serve_the_runs_releases(
    scenarios: &[&'static Scenario],
    ready: &[(&'static str, PathBuf)],
) -> anyhow::Result<()> {
    let yori = ready.iter().find(|(name, _)| *name == "yori").map(|(_, path)| path.as_path());
    let own = match yori {
        Some(yori) => own_release(scenarios, yori)?,
        None => None,
    };
    let latest = match scenarios.iter().any(|s| installs_the_latest_release(s)) {
        true => Some(daemon_release().fetched(&daemon_release().which()?, vec![this_systems_build()?])?),
        false => None,
    };
    serve_releases(ServedReleases { own, latest });
    Ok(())
}

/// A release whose daemon has no usage ID to tell.
const BEFORE_USAGE_IDS: &str = "0.1.27";

/// `yori` as it was before daemons had usage IDs, fetched and checked: an
/// older daemon for a machine to run (`MachineBuilder::running`).
pub async fn release_before_usage_ids() -> anyhow::Result<PathBuf> {
    let fetched = tokio::task::spawn_blocking(|| {
        daemon_release().fetched(&Which::Version(BEFORE_USAGE_IDS.into()), vec![this_systems_build()?])
    });
    let file = this_systems_build()?;
    let path = fetched.await??.file(&file).map(Path::to_path_buf);
    path.ok_or_else(|| anyhow::anyhow!("the fetcher kept no {file}"))
}

/// Whether running `yori` (the one `YORI_BIN` names, which a runner
/// started without it fetches as a release) is a local build: then its
/// `yori connect` sends a server only its servers folder's build, which
/// `YORI_SERVER_BUILD` names, and this end can't make.
pub(crate) fn runs_a_local_yori() -> bool {
    let named = std::env::var_os(YORI_BIN).map(PathBuf::from);
    named.is_some_and(|yori| version_of(&yori).is_ok_and(|held| !yori_version::Version::parse(&held).released))
}

/// The release `yori` is, when it is a released build (its `--version`
/// reads as released, whatever named it): its signed list, and, when one
/// of `scenarios` reaches a server, its static Linux build for this host's
/// architecture.
fn own_release(scenarios: &[&'static Scenario], yori: &Path) -> anyhow::Result<Option<Fetched>> {
    let held = version_of(yori)?;
    let runs = yori_version::Version::parse(&held);
    if !runs.released {
        return Ok(None);
    }
    let files = match reaches_servers(scenarios) {
        true => vec![yori_release::build_name("linux", std::env::consts::ARCH).map_err(anyhow::Error::msg)?],
        false => Vec::new(),
    };
    Ok(Some(daemon_release().fetched(&Which::Version(runs.release.to_string()), files)?))
}

/// Whether `scenario` installs the latest release in its story: it is
/// tagged `update` (S-120).
fn installs_the_latest_release(scenario: &Scenario) -> bool {
    scenario.tags.contains(&"update")
}

/// This system's build of a release, or why no release runs here.
fn this_systems_build() -> anyhow::Result<String> {
    (daemon_release().file)().map_err(|why| anyhow::anyhow!("no release runs here: {why}"))
}
