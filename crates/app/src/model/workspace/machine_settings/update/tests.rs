use super::*;
use crate::model::machines::tests_support::build;

#[test]
fn an_app_and_a_daemon_compare_by_release_alone_never_by_commit() {
    // Built from two repositories: their commits say nothing of each other.
    let c = |app: &str, daemon: &str| Compared::of(app, Some(&build(daemon)));
    assert_eq!(c("0.2.0+aaaaaaa", "0.2.0+bbbbbbb"), Compared::Same, "both released");
    assert_eq!(c("0.2.0+aaaaaaa", "0.2.0+bbbbbbb.local"), Compared::Same, "a local daemon of the release");
    assert_eq!(c("0.2.0+aaaaaaa.local", "0.2.0+bbbbbbb"), Compared::Same, "a local app of the release");
    assert_eq!(c("0.2.0+unknown.local", "0.2.0+bbbbbbb.local"), Compared::Same, "an app that doesn't say");
    assert_eq!(c("0.2.0+aaaaaaa", "0.2.0"), Compared::Same, "a daemon that doesn't say how it was made");
    assert_eq!(c("0.2.1+aaaaaaa", "0.2.0+aaaaaaa"), Compared::Behind, "an older release, though one commit");
    assert_eq!(c("0.2.0+aaaaaaa", "0.1.0"), Compared::Behind);
    assert_eq!(c("0.2.0+aaaaaaa", "0.10.0+bbbbbbb"), Compared::Different, "newer");
    assert_eq!(c("0.2.0+aaaaaaa", "0.3.0"), Compared::Different);
    assert_eq!(Compared::of("0.2.0+aaaaaaa", None), Compared::Unknown);
}

#[test]
fn a_version_shows_its_commit_and_a_typed_one_is_checked() {
    assert_eq!(version_shown("0.2.0+aaaaaaa"), "0.2.0 (aaaaaaa)");
    assert!(version_problem("").is_none() && version_problem("v0.2.0").is_none());
    assert!(version_problem("0.2").is_some() && version_problem("0.2.0; rm").is_some());
}
