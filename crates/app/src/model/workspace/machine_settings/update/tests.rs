use super::*;

#[test]
fn versions_compare_by_release_then_commit_unless_both_are_released_or_one_is_bare() {
    let c = |a: &str, b: &str| Compared::of(Some(a), Some(b));
    assert_eq!(c("0.2.0+aaaaaaa", "0.2.0+aaaaaaa.local"), Compared::Same, "a local build of it");
    assert_eq!(c("0.2.1+aaaaaaa", "0.2.0+bbbbbbb"), Compared::Behind);
    assert_eq!(c("0.2.0+aaaaaaa", "0.1.0"), Compared::Behind, "a daemon says its release alone");
    assert_eq!(c("0.2.0+aaaaaaa", "0.2.0"), Compared::Same, "a daemon of the release");
    assert_eq!(c("0.2.0+aaaaaaa.local", "0.2.0"), Compared::Same, "a local app, a daemon of its release");
    assert_eq!(c("0.2.0", "0.2.0+bbbbbbb.local"), Compared::Same, "either side bare: by release alone");
    assert_eq!(c("0.2.0", "0.1.0+bbbbbbb"), Compared::Behind);
    assert_eq!(c("0.2.0+aaaaaaa", "0.3.0"), Compared::Different, "a daemon of a newer release");
    assert_eq!(c("0.2.0+aaaaaaa", "0.2.0+bbbbbbb"), Compared::Same, "one release's two released parts");
    assert_eq!(c("0.2.0+aaaaaaa.local", "0.2.0+aaaaaaa"), Compared::Same, "a local app of the release's commit");
    assert_eq!(c("0.2.0+aaaaaaa", "0.2.0+bbbbbbb.local"), Compared::Different);
    assert_eq!(c("0.2.0+aaaaaaa.local", "0.2.0+bbbbbbb"), Compared::Different, "a local app of another commit");
    assert_eq!(c("0.2.0+unknown.local", "0.2.0+bbbbbbb"), Compared::Different, "a local build that doesn't say");
    assert_eq!(c("0.2.0+aaaaaaa", "0.10.0+bbbbbbb"), Compared::Different, "newer");
    assert_eq!(Compared::of(None, Some("0.2.0")), Compared::Unknown);
    assert_eq!(version_shown("0.2.0+aaaaaaa"), "0.2.0 (aaaaaaa)");
    assert!(version_problem("").is_none() && version_problem("v0.2.0").is_none());
    assert!(version_problem("0.2").is_some() && version_problem("0.2.0; rm").is_some());
}
