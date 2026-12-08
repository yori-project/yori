use super::command::plain;
use super::*;

#[test]
fn a_body_is_shown_as_written_never_read_as_markup() {
    assert_eq!(plain("Fix A & B <b>now</b>"), "Fix A &amp; B &lt;b&gt;now&lt;/b&gt;");
    assert_eq!(plain("plain words\non studio"), "plain words\non studio");
}

#[test]
fn a_harness_build_runs_only_its_stand_in_and_otherwise_the_platforms_way() {
    let dir = std::env::temp_dir().join(format!("yori-notify-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fake = dir.join("notify-send");
    std::fs::write(&fake, "#!/bin/sh\n").unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = Some(OsString::from(format!("/nowhere:{}", dir.display())));
    // A harness build: never notify-send from PATH, only its stand-in,
    // named by an absolute path; else counted only.
    assert_eq!(choose(true, None, false, path.clone()), Choice::Counted);
    assert_eq!(choose(true, Some("notify-send".into()), false, path.clone()), Choice::Counted);
    let stand_in = Choice::Command { program: "/s/fake".into(), stand_in: true };
    assert_eq!(choose(true, Some("/s/fake".into()), true, path.clone()), stand_in);
    // Shipped: macOS's framework; elsewhere notify-send found on PATH.
    assert_eq!(choose(false, Some("/s/fake".into()), true, path.clone()), Choice::Mac);
    assert_eq!(choose(false, None, false, path), Choice::Command { program: fake.clone(), stand_in: false });
    // Not there (or not runnable): none, saying why.
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o644)).unwrap();
    let none = choose(false, None, false, Some(dir.clone().into_os_string()));
    assert!(matches!(&none, Choice::None(why) if why.contains("notify-send isn't installed")), "{none:?}");
    assert!(matches!(choose(false, None, false, None), Choice::None(_)));

    std::fs::remove_dir_all(&dir).unwrap();
}
