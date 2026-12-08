use super::*;
use std::collections::HashMap;

/// A home that stands for the person's real one (what the user
/// database says): these tests only work out paths, never write.
const HOME: &str = "/tmp/yori-places-test/realhome";

fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let map: HashMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    move |name| map.get(name).map(OsString::from)
}

fn real_bin() -> PathBuf {
    Path::new(HOME).join(".local/bin")
}

fn check(pairs: &[(&str, &str)], bin: &Path, platform: Platform) -> Result<Places, String> {
    places_for(env(pairs), bin, platform, Some(PathBuf::from(HOME)), Asked::Decide)
}

/// A trial with every place given in scratch, plus `extra` (which
/// replaces any of the same name).
fn trial(extra: &[(&'static str, String)]) -> Vec<(&'static str, String)> {
    let mut pairs: Vec<(&str, String)> = vec![
        ("HOME", HOME.into()),
        ("YORI_HOME", "/tmp/s/home".into()),
        ("XDG_DATA_HOME", "/tmp/s/data".into()),
        ("YORI_APPS_DIR", "/tmp/s/Applications".into()),
        ("YORI_APP_HOME", "/tmp/s/app".into()),
    ];
    for (k, v) in extra {
        pairs.retain(|(name, _)| name != k);
        pairs.push((k, v.clone()));
    }
    pairs
}

fn check_trial(extra: &[(&'static str, String)], bin: &Path, platform: Platform) -> Result<Places, String> {
    let pairs = trial(extra);
    let refs: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    check(&refs, bin, platform)
}

#[test]
fn the_defaults_all_come_from_home() {
    let linux = check(&[("HOME", HOME)], &real_bin(), Platform::Linux).unwrap();
    assert_eq!(linux.data_dir, Path::new(HOME).join(".local/share"));
    assert_eq!(linux.app_home, Path::new(HOME).join(".local/state/yori"));
    assert!(!linux.trial);
    let yori_home = format!("{HOME}//.yori/");
    let mac =
        check(&[("HOME", HOME), ("YORI_HOME", &yori_home)], Path::new(&format!("{HOME}/.local/bin/")), Platform::Mac)
            .unwrap();
    assert_eq!(mac.apps_dir, Path::new(HOME).join("Applications"));
    assert_eq!(mac.app_home, Path::new(HOME).join("Library/Application Support/Yori"));
}

#[test]
fn another_install_folder_alone_is_refused_naming_the_apps_folders() {
    let why = check(&[("HOME", HOME)], Path::new("/tmp/s/bin"), Platform::Linux).unwrap_err();
    assert!(why.contains("the install folder is /tmp/s/bin, not ~/.local/bin"), "{why}");
    assert!(why.contains("set XDG_DATA_HOME and YORI_APP_HOME too, each to an absolute folder"), "{why}");
    let why = check(&[("HOME", HOME)], Path::new("/tmp/s/bin"), Platform::Mac).unwrap_err();
    assert!(why.contains("set YORI_APPS_DIR and YORI_APP_HOME too"), "{why}");
    assert!(why.contains("(`just apps_dir=<folder>` sets YORI_APPS_DIR)"), "{why}");
}

#[test]
fn another_yori_home_alone_is_a_trial_too() {
    let why = check(&[("HOME", HOME), ("YORI_HOME", "/tmp/s/home")], &real_bin(), Platform::Linux).unwrap_err();
    assert!(why.starts_with("nothing installed: YORI_HOME is /tmp/s/home, not ~/.yori, so this is a trial"), "{why}");
    let why =
        check(&[("HOME", HOME), ("YORI_HOME", "/tmp/s/home")], Path::new("/tmp/s/bin"), Platform::Linux).unwrap_err();
    assert!(why.contains("install folder") && why.contains("YORI_HOME"), "{why}");
}

#[test]
fn a_scratch_home_alone_is_a_trial() {
    // HOME moved, everything else at its defaults under it.
    let why = check(&[("HOME", "/tmp/s/h")], Path::new("/tmp/s/h/.local/bin"), Platform::Linux).unwrap_err();
    assert!(why.contains(&format!("HOME is /tmp/s/h, not your home {HOME}")), "{why}");
    assert!(why.contains("set XDG_DATA_HOME and YORI_APP_HOME too"), "{why}");
}

#[test]
fn half_given_is_still_refused_naming_only_what_is_missing() {
    let e = [("HOME", HOME), ("YORI_HOME", "/tmp/s/home"), ("XDG_DATA_HOME", "/tmp/s/data")];
    let why = check(&e, Path::new("/tmp/s/bin"), Platform::Linux).unwrap_err();
    let wanted =
        format!("set YORI_APP_HOME too, to an absolute folder of the same trial other than {HOME}/.local/state/yori,");
    assert!(why.contains(&wanted), "{why}");
}

#[test]
fn a_trial_needs_no_yori_home_from_the_app() {
    let e = [("HOME", HOME), ("XDG_DATA_HOME", "/tmp/s/data"), ("YORI_APP_HOME", "/tmp/s/app")];
    let places = check(&e, Path::new("/tmp/s/bin"), Platform::Linux).unwrap();
    assert!(places.trial);
}

#[test]
fn a_trial_with_every_place_given_goes_only_there() {
    for platform in [Platform::Linux, Platform::Mac] {
        let p = check_trial(&[], Path::new("/tmp/s/bin"), platform).unwrap();
        assert_eq!(p.app_home, Path::new("/tmp/s/app"));
        assert!(p.trial);
        match platform {
            Platform::Linux => assert_eq!(p.data_dir, Path::new("/tmp/s/data")),
            Platform::Mac => assert_eq!(p.apps_dir, Path::new("/tmp/s/Applications")),
        }
    }
}

#[test]
fn a_trial_refuses_an_exported_real_data_folder() {
    // Dotfiles that export XDG_DATA_HOME=$HOME/.local/share.
    let why =
        check_trial(&[("XDG_DATA_HOME", format!("{HOME}/.local/share"))], Path::new("/tmp/s/bin"), Platform::Linux)
            .unwrap_err();
    assert!(why.contains(&format!("XDG_DATA_HOME ({HOME}/.local/share) is the real")), "{why}");
    // Or a folder inside it.
    let why =
        check_trial(&[("XDG_DATA_HOME", format!("{HOME}/.local/share/x"))], Path::new("/tmp/s/bin"), Platform::Linux)
            .unwrap_err();
    assert!(why.contains("is inside the real"), "{why}");
    let why = check_trial(&[("YORI_APPS_DIR", format!("{HOME}/Applications"))], Path::new("/tmp/s/bin"), Platform::Mac)
        .unwrap_err();
    assert!(why.contains("YORI_APPS_DIR"), "{why}");
}

#[test]
fn a_trial_refuses_the_real_app_home_and_leaves_yori_home_to_yori() {
    // The real app's state folder would be asked whether it runs.
    let why = check_trial(
        &[("YORI_APP_HOME", format!("{HOME}/.local/state/yori"))],
        Path::new("/tmp/s/bin"),
        Platform::Linux,
    )
    .unwrap_err();
    assert!(why.contains("YORI_APP_HOME"), "{why}");
    let why = check_trial(
        &[("YORI_APP_HOME", format!("{HOME}/Library/Application Support/Yori"))],
        Path::new("/tmp/s/bin"),
        Platform::Mac,
    )
    .unwrap_err();
    assert!(why.contains("YORI_APP_HOME"), "{why}");
    // `yori`'s own check refuses the real daemon's home: not the app's.
    let yori_home = check_trial(&[("YORI_HOME", format!("{HOME}/.yori"))], Path::new("/tmp/s/bin"), Platform::Linux);
    assert!(yori_home.is_ok_and(|p| p.trial));
    let app_home =
        check_trial(&[("YORI_APP_HOME", format!("{HOME}/.yori/app"))], Path::new("/tmp/s/bin"), Platform::Linux);
    assert!(app_home.is_ok(), "the app's folders aren't compared with ~/.yori");
}

#[test]
fn the_real_app_folders_follow_the_xdg_variables() {
    // XDG_STATE_HOME moves the real app's state folder, and an app started
    // without it uses the one in the home: both are refused.
    let moved = [("XDG_STATE_HOME", "/tmp/xdg/state".to_string()), ("YORI_APP_HOME", "/tmp/xdg/state/yori".into())];
    let why = check_trial(&moved, Path::new("/tmp/s/bin"), Platform::Linux).unwrap_err();
    assert!(why.contains("YORI_APP_HOME (/tmp/xdg/state/yori) is the real /tmp/xdg/state/yori;"), "{why}");
    let under_home =
        [("XDG_STATE_HOME", "/tmp/xdg/state".to_string()), ("YORI_APP_HOME", format!("{HOME}/.local/state/yori"))];
    let why = check_trial(&under_home, Path::new("/tmp/s/bin"), Platform::Linux).unwrap_err();
    assert!(why.contains(&format!("is the real {HOME}/.local/state/yori;")), "{why}");
    let config =
        [("XDG_CONFIG_HOME", "/tmp/xdg/config".to_string()), ("YORI_CONFIG_HOME", "/tmp/xdg/config/yori/x".into())];
    let why = check_trial(&config, Path::new("/tmp/s/bin"), Platform::Mac).unwrap_err();
    assert!(
        why.contains("YORI_CONFIG_HOME (/tmp/xdg/config/yori/x) is inside the real /tmp/xdg/config/yori;"),
        "{why}"
    );
}

#[test]
fn with_a_scratch_home_the_real_homes_places_are_still_refused() {
    // HOME moved to scratch, XDG_DATA_HOME still exported to the real one.
    let extra = [("HOME", "/tmp/s/h".to_string()), ("XDG_DATA_HOME", format!("{HOME}/.local/share"))];
    let why = check_trial(&extra, Path::new("/tmp/s/bin"), Platform::Linux).unwrap_err();
    assert!(why.contains("is the real"), "{why}");
    // And HOME's own defaults, which may be someone's real ones.
    let extra = [("HOME", "/tmp/s/h".to_string())];
    let why = check_trial(&extra, Path::new("/tmp/s/h/.local/bin"), Platform::Linux).unwrap_err();
    assert!(why.contains("the install folder (/tmp/s/h/.local/bin) is HOME's default /tmp/s/h/.local/bin"), "{why}");
}

#[test]
fn a_symlink_to_a_real_place_is_refused() {
    // A scratch-looking folder that is the real bin folder.
    let root = std::env::temp_dir().join(format!("yori-places-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let real = root.join("real");
    std::fs::create_dir_all(real.join(".local/bin")).unwrap();
    std::fs::create_dir_all(root.join("s")).unwrap();
    std::os::unix::fs::symlink(real.join(".local/bin"), root.join("s/link")).unwrap();
    std::os::unix::fs::symlink(real.join(".local"), root.join("s/local")).unwrap();
    let pairs = [
        ("HOME", real.to_str().unwrap()),
        ("YORI_HOME", "/tmp/s/home"),
        ("XDG_DATA_HOME", "/tmp/s/data"),
        ("YORI_APP_HOME", "/tmp/s/app"),
    ];
    let why =
        places_for(env(&pairs), &root.join("s/link"), Platform::Linux, Some(real.clone()), Asked::Decide).unwrap_err();
    assert!(why.contains("the install folder"), "{why}");
    // Through a link to a folder above it, to a place that doesn't exist yet.
    let data = root.join("s/local/share/new");
    let pairs = [
        ("HOME", real.to_str().unwrap()),
        ("YORI_HOME", "/tmp/s/home"),
        ("XDG_DATA_HOME", data.to_str().unwrap()),
        ("YORI_APP_HOME", "/tmp/s/app"),
    ];
    let why = places_for(env(&pairs), Path::new("/tmp/s/bin"), Platform::Linux, Some(real.clone()), Asked::Decide)
        .unwrap_err();
    assert!(why.contains("XDG_DATA_HOME") && why.contains("is inside the real"), "{why}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_relative_folder_is_always_refused() {
    let why = check(&[("HOME", HOME), ("XDG_DATA_HOME", "rel/data")], &real_bin(), Platform::Linux).unwrap_err();
    assert!(why.contains("XDG_DATA_HOME is rel/data, a relative folder"), "{why}");
    let why = check(&[("HOME", HOME), ("YORI_APP_HOME", "app")], &real_bin(), Platform::Mac).unwrap_err();
    assert!(why.contains("YORI_APP_HOME is app"), "{why}");
    let why = check(&[("HOME", HOME), ("YORI_APPS_DIR", "Apps")], &real_bin(), Platform::Mac).unwrap_err();
    assert!(why.contains("YORI_APPS_DIR is Apps"), "{why}");
    let why = check(&[("HOME", HOME)], Path::new("bin"), Platform::Linux).unwrap_err();
    assert_eq!(why, "nothing installed: the install folder is bin, a relative folder; set it to an absolute one");
}

#[test]
fn without_a_home_only_a_fully_given_install_goes_ahead() {
    let real = Some(PathBuf::from(HOME));
    let why = places_for(env(&[]), Path::new("/tmp/s/bin"), Platform::Linux, real.clone(), Asked::Decide).unwrap_err();
    assert!(why.contains("XDG_DATA_HOME"), "{why}");
    let e = env(&[("XDG_DATA_HOME", "/tmp/s/data"), ("YORI_APP_HOME", "/tmp/s/app")]);
    let given = places_for(e, Path::new("/tmp/s/bin"), Platform::Linux, real, Asked::Decide);
    assert!(given.is_ok_and(|p| p.data_dir == Path::new("/tmp/s/data")));
}

#[test]
fn a_link_then_dot_dot_into_a_real_place_is_refused() {
    // `link2` points into the real ~/.local/share/sub, so `link2/../x` is
    // the real ~/.local/share/x, as the kernel walks it.
    let root = std::env::temp_dir().join(format!("yori-places-dotdot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let real = root.join("real");
    std::fs::create_dir_all(real.join(".local/share/sub")).unwrap();
    std::fs::create_dir_all(root.join("s")).unwrap();
    std::os::unix::fs::symlink(real.join(".local/share/sub"), root.join("s/link2")).unwrap();
    let through = root.join("s/link2/../x");
    let pairs = [
        ("HOME", real.to_str().unwrap()),
        ("YORI_HOME", "/tmp/s/home"),
        ("XDG_DATA_HOME", through.to_str().unwrap()),
        ("YORI_APP_HOME", "/tmp/s/app"),
    ];
    let why = places_for(env(&pairs), Path::new("/tmp/s/bin"), Platform::Linux, Some(real.clone()), Asked::Decide)
        .unwrap_err();
    assert!(why.contains("XDG_DATA_HOME") && why.contains("is inside the real"), "{why}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_trial_refuses_the_real_config_folder_and_a_relative_one() {
    let why =
        check_trial(&[("YORI_CONFIG_HOME", format!("{HOME}/.config/yori"))], Path::new("/tmp/s/bin"), Platform::Linux)
            .unwrap_err();
    assert!(why.contains(&format!("YORI_CONFIG_HOME ({HOME}/.config/yori) is the real")), "{why}");
    let why = check_trial(&[("YORI_CONFIG_HOME", "cfg".into())], Path::new("/tmp/s/bin"), Platform::Mac).unwrap_err();
    assert!(why.contains("YORI_CONFIG_HOME is cfg, a relative folder"), "{why}");
    assert!(
        check_trial(&[("YORI_CONFIG_HOME", "/tmp/s/cfg".into())], Path::new("/tmp/s/bin"), Platform::Linux).is_ok()
    );
}

#[test]
fn the_real_home_itself_or_a_folder_holding_it_is_refused() {
    // XDG_DATA_HOME=$HOME would write ~/applications and ~/icons.
    let why =
        check_trial(&[("XDG_DATA_HOME", HOME.to_string())], Path::new("/tmp/s/bin"), Platform::Linux).unwrap_err();
    assert!(why.contains(&format!("XDG_DATA_HOME ({HOME}) is the real home")), "{why}");
    let why =
        check_trial(&[("YORI_APP_HOME", "/tmp/yori-places-test".into())], Path::new("/tmp/s/bin"), Platform::Linux)
            .unwrap_err();
    assert!(why.contains("holds the real home"), "{why}");
    let why = check_trial(&[], Path::new("/"), Platform::Mac).unwrap_err();
    assert!(why.contains("the install folder (/) holds the real home"), "{why}");
    // A moved HOME no one here owns (it isn't there) may be someone's real one.
    let extra = [("HOME", "/tmp/s/h".to_string()), ("YORI_APPS_DIR", "/tmp/s/h".to_string())];
    let why = check_trial(&extra, Path::new("/tmp/s/bin"), Platform::Mac).unwrap_err();
    assert!(why.contains("YORI_APPS_DIR (/tmp/s/h) is HOME, which may be someone's real home"), "{why}");
    let extra = [("HOME", "/tmp/s/h".to_string()), ("YORI_APPS_DIR", "/tmp/s".to_string())];
    let why = check_trial(&extra, Path::new("/tmp/s/bin"), Platform::Mac).unwrap_err();
    assert!(why.contains("YORI_APPS_DIR (/tmp/s) holds HOME, which may be someone's real home"), "{why}");
}

#[test]
fn said_real_goes_where_it_is_told_and_is_no_trial() {
    let bin = Path::new("/tmp/s/bin");
    let real = |pairs: &[(&str, &str)]| places_for(env(pairs), bin, Platform::Linux, Some(HOME.into()), Asked::Real);
    let places = real(&[("HOME", HOME)]).expect("no trial rule");
    assert!(!places.trial);
    assert_eq!(places.data_dir, Path::new(HOME).join(".local/share"));
    assert_eq!(places.app_home, Path::new(HOME).join(".local/state/yori"));
    let no_home = "nothing installed: HOME isn't set to an absolute folder";
    assert_eq!(real(&[]).unwrap_err(), no_home, "the defaults need a home");
    let given = real(&[("XDG_DATA_HOME", "/tmp/s/data"), ("YORI_APP_HOME", "/tmp/s/app")]).expect("none needed");
    assert_eq!(
        (given.data_dir.as_path(), given.app_home.as_path()),
        (Path::new("/tmp/s/data"), Path::new("/tmp/s/app"))
    );
    let relative = "nothing installed: XDG_DATA_HOME is rel, a relative folder; set it to an absolute one";
    assert_eq!(real(&[("HOME", HOME), ("XDG_DATA_HOME", "rel")]).unwrap_err(), relative);
}
