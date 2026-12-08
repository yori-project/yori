//! A release's `yori` as a machine's new build: the harness
//! makes another build that behaves the same by rewriting the build salt,
//! which every build keeps, found exactly once. The app's end runs its
//! machines on a release's `yori`, so that must hold of a release's own
//! build and of a release-shaped one: the copy says the release's version
//! and differs from the original in the salt's bytes alone. One fetches a
//! release and the other needs a release-shaped `yori`, so both are ignored
//! by `cargo test`; `just app-scenarios-as-released` runs them.

use std::path::{Path, PathBuf};
use yori_release::{Program, Which};
use yori_scenario::fetching::{self, Source, Wanted};

/// What every build keeps before its salt (`yori`'s `BUILD_SALT`).
const SALT: &[u8] = b"yori-build-salt:";

/// The salt's digits after it.
const SALT_DIGITS: usize = 16;

#[tokio::test]
#[ignore = "fetches a release: `just app-scenarios-as-released` runs it"]
async fn a_releases_yori_with_its_salt_rewritten_says_the_release_and_differs_in_the_salt_alone() {
    let name = yori_release::build_name(std::env::consts::OS, std::env::consts::ARCH).unwrap();
    let named = std::env::var("YORI_DAEMON_RELEASE").ok();
    let which = Which::parse(named.as_deref()).unwrap();
    let wanted = Wanted { program: Program::Yori, which, files: vec![name.clone()] };
    let cache = fetching::cache_of(Program::Yori).unwrap();
    let fetched = fetching::fetched(&Source::published(Program::Yori).unwrap(), &cache, &wanted).await.unwrap();
    let yori = fetched.file(&name).unwrap().to_path_buf();
    let release = format!("{} ({})", fetched.sums.version, &fetched.sums.commit[..7]);
    salt_rewritten(&yori, &release);
}

#[test]
#[ignore = "needs a release-shaped yori as YORI_BIN: `just app-scenarios-as-released` builds it and runs this"]
fn a_release_shaped_yori_with_its_salt_rewritten_says_the_release_and_differs_in_the_salt_alone() {
    let yori = PathBuf::from(std::env::var_os(yori_scenario::YORI_BIN).expect("YORI_BIN names the yori"));
    let held = yori_scenario::version_of(&yori).unwrap();
    let version = yori_version::Version::parse(&held);
    assert!(version.released, "{} says {held}, not a released build", yori.display());
    salt_rewritten(&yori, &version.shown());
}

/// `yori`, which says `release` (`0.4.38 (acc8b52)`), made into its next
/// build as a machine's is: the copy runs and says it too, and differs from
/// it in the salt's digits alone, the salt found exactly once.
fn salt_rewritten(yori: &Path, release: &str) {
    let original = std::fs::read(yori).unwrap();
    let salts: Vec<usize> =
        original.windows(SALT.len()).enumerate().filter(|(_, w)| *w == SALT).map(|(i, _)| i).collect();
    assert_eq!(salts.len(), 1, "{} holds its salt {} times", yori.display(), salts.len());
    let digits = salts[0] + SALT.len()..salts[0] + SALT.len() + SALT_DIGITS;

    let dir = std::env::temp_dir().join(format!("yori-released-build-{}", std::process::id()));
    let copy = dir.join("yori");
    let next = yori_scenario::next_build_of(yori, &copy).unwrap();
    assert_eq!(next.len(), original.len());
    let differ: Vec<usize> = (0..next.len()).filter(|&i| next[i] != original[i]).collect();
    assert!(!differ.is_empty(), "the copy is the same build");
    assert!(differ.iter().all(|i| digits.contains(i)), "bytes outside the salt differ: {differ:?}");

    let said = std::process::Command::new(&copy).arg("--version").env("YORI_HOME", "/dev/null").output().unwrap();
    let said = String::from_utf8_lossy(&said.stdout);
    assert_eq!(said.lines().next(), Some(format!("yori {release}").as_str()), "the copy said {said:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
