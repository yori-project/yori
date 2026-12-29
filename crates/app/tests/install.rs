//! The install recipe (as `just install` runs it)
//! refusing an install that would mix a trial with the real setup, and going
//! only where it's told when every place is given. Each case runs with
//! `YORI_TEST_REAL_HOME` and `HOME` the same scratch folder, standing for
//! the person's real home (only a debug build takes it), and checks nothing
//! was written there. `/usr/bin/true` (on Linux and the Mac alike; the Mac
//! has no `/bin/true`) stands in for `yori` (every command it's asked
//! succeeds, its own check of its folders among them, and no daemon runs),
//! so those cases test the app's check alone; one case runs the real `yori`
//! the app's tests are given, both checks speaking at once. The app is this
//! build's, installed by its `yori-app-install`. No display is needed.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Trial {
    root: PathBuf,
}

impl Trial {
    fn new(name: &str) -> Trial {
        let root = std::env::temp_dir().join(format!("yori-install-recipe-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("realhome")).unwrap();
        Trial { root }
    }

    fn path(&self, rest: &str) -> PathBuf {
        self.root.join(rest)
    }

    /// Run the recipe into `dir` with `env` besides `HOME` (the stand-in
    /// real home) and a bare `PATH`: whether it succeeded, and what it said.
    fn install(&self, dir: &Path, env: &[(&str, String)], with_app: bool) -> (bool, String) {
        self.install_with(Path::new("/usr/bin/true"), &[], dir, env, with_app)
    }

    /// [`Trial::install`], installing `yori`, with `args` before `dir`.
    fn install_with(
        &self,
        yori: &Path,
        args: &[&str],
        dir: &Path,
        env: &[(&str, String)],
        with_app: bool,
    ) -> (bool, String) {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/install.sh");
        let mut cmd = Command::new("/bin/bash");
        cmd.arg(script)
            .args(args)
            .arg(dir)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", self.path("realhome"))
            .env("YORI_TEST_REAL_HOME", self.path("realhome"))
            .env("YORI_INSTALL_FROM", yori)
            .envs(env.iter().map(|(k, v)| (k, v)));
        if with_app {
            cmd.env("YORI_INSTALL_APP_FROM", env!("CARGO_BIN_EXE_yori-app"));
        }
        let out = cmd.output().expect("running the install recipe");
        let said = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
        (out.status.success(), said)
    }

    /// Every file under the stand-in real home.
    fn written_at_home(&self) -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() { walk(&path, out) } else { out.push(path) }
            }
        }
        let mut files = Vec::new();
        walk(&self.path("realhome"), &mut files);
        files
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn the_old_half_scratch_command_is_refused_and_writes_nothing() {
    // YORI_HOME and the install folder moved, nothing else: as the
    // documented scratch install once was.
    let t = Trial::new("half");
    let (ok, said) = t.install(&t.path("bin"), &[("YORI_HOME", t.path("home").display().to_string())], true);
    assert!(!ok, "{said}");
    let wanted =
        if cfg!(target_os = "macos") { "YORI_APPS_DIR and YORI_APP_HOME" } else { "XDG_DATA_HOME and YORI_APP_HOME" };
    assert!(said.contains(&format!("set {wanted} too, each to")), "it names the app's folders to set: {said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
    assert!(!t.path("bin").exists(), "nothing installed: {said}");
}

#[test]
fn another_install_folder_alone_is_refused() {
    let t = Trial::new("folder");
    let (ok, said) = t.install(&t.path("bin"), &[], true);
    assert!(!ok && said.contains("the install folder is"), "{said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
}

#[test]
fn a_relative_folder_is_refused_even_with_the_defaults() {
    let t = Trial::new("relative");
    let bin = t.path("realhome/.local/bin");
    let name = if cfg!(target_os = "macos") { "YORI_APPS_DIR" } else { "XDG_DATA_HOME" };
    let (ok, said) = t.install(&bin, &[(name, "rel/data".to_string())], true);
    assert!(!ok && said.contains(&format!("{name} is rel/data, a relative folder")), "{said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
}

/// Every place of a trial given, in its own folders, with `extra` in place
/// of any of the same name.
fn full_trial(t: &Trial, extra: &[(&'static str, String)]) -> Vec<(&'static str, String)> {
    let mut env = vec![
        ("YORI_HOME", t.path("home").display().to_string()),
        ("YORI_APP_HOME", t.path("app").display().to_string()),
        ("XDG_DATA_HOME", t.path("data").display().to_string()),
        ("YORI_APPS_DIR", t.path("Applications").display().to_string()),
    ];
    for (k, v) in extra {
        env.retain(|(name, _)| name != k);
        env.push((k, v.clone()));
    }
    env
}

#[test]
fn a_trial_with_every_place_given_goes_only_there() {
    let t = Trial::new("given");
    let (ok, said) = t.install(&t.path("bin"), &full_trial(&t, &[]), true);
    assert!(ok, "{said}");
    assert!(t.path("bin/yori").is_file());
    if cfg!(target_os = "macos") {
        assert!(t.path("Applications/Yori.app/Contents/MacOS/yori-app").is_file(), "{said}");
    } else {
        assert!(t.path("bin/yori-app").is_file(), "{said}");
        let entry = std::fs::read_to_string(t.path("data/applications/yori.desktop")).unwrap();
        let bin = t.path("bin");
        let exec = format!("Exec=env YORI_APP_YORI={}/yori {}/yori-app", bin.display(), bin.display());
        assert!(entry.lines().any(|l| l == exec), "{entry}");
    }
    assert!(!said.contains("quit and reopen"), "no app runs: {said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
}

#[test]
fn yori_alone_still_installs_into_a_trial_folder_as_the_restart_tests_and_s023_do() {
    let t = Trial::new("yori-alone");
    let (ok, said) = t.install(&t.path("bin"), &[("YORI_HOME", t.path("home").display().to_string())], false);
    assert!(ok, "{said}");
    assert!(t.path("bin/yori").is_file());
    assert!(!t.path("bin/yori-app").exists(), "{said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
}

#[test]
fn a_moved_home_with_everything_at_its_defaults_is_a_trial_and_refused() {
    // HOME isn't this user's home (the stand-in for the user database's).
    let t = Trial::new("defaults");
    let other = t.path("other");
    std::fs::create_dir_all(&other).unwrap();
    let env = [("HOME", other.display().to_string())];
    let (ok, said) = t.install(&other.join(".local/bin"), &env, true);
    assert!(!ok && said.contains(&format!("HOME is {}, not your home", other.display())), "{said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
    assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0, "nothing written in HOME: {said}");
}

#[test]
fn both_checks_speak_at_once_naming_everything_a_trial_must_set() {
    // The install folder moved alone, with the `yori` the app's tests are
    // given: the app names its folders, `yori` its home, in one run. That
    // `yori` may be a release, which takes the user database's home for the
    // real one (so it also finds HOME moved), or one from before its own
    // check, which the install script refuses by name.
    let t = Trial::new("both");
    let (ok, said) = t.install_with(&super::yori(), &[], &t.path("bin"), &[], true);
    assert!(!ok, "{said}");
    let app =
        if cfg!(target_os = "macos") { "YORI_APPS_DIR and YORI_APP_HOME" } else { "XDG_DATA_HOME and YORI_APP_HOME" };
    let app_said = said.lines().find(|l| l.starts_with("yori-app-install: nothing installed: the install folder is"));
    assert!(app_said.is_some_and(|l| l.contains(&format!("set {app} too, each to"))), "{said}");
    let yori_said = said.lines().find(|l| {
        (l.starts_with("yori: nothing installed: ")
            && l.contains("set YORI_HOME too, to an absolute folder of the same trial"))
            || (l.starts_with("nothing installed: ")
                && l.ends_with(
                    "is a yori from before `yori check-install`, so it can't say whether it may be installed here",
                ))
    });
    assert!(yori_said.is_some(), "{said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
    assert!(!t.path("bin").exists(), "nothing installed: {said}");
}

#[test]
fn a_trial_refuses_an_exported_xdg_data_home_at_the_real_default() {
    // Dotfiles that export XDG_DATA_HOME=$HOME/.local/share.
    let t = Trial::new("case4");
    let name = if cfg!(target_os = "macos") { "YORI_APPS_DIR" } else { "XDG_DATA_HOME" };
    let real = if cfg!(target_os = "macos") { "realhome/Applications" } else { "realhome/.local/share" };
    let env = full_trial(&t, &[(name, t.path(real).display().to_string())]);
    let (ok, said) = t.install(&t.path("bin"), &env, true);
    assert!(!ok && said.contains(&format!("{name} (")) && said.contains("is the real"), "{said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
    assert!(!t.path("bin").exists(), "nothing installed: {said}");
}

#[test]
fn a_trial_refuses_the_real_app_home() {
    // The real app would be asked whether it runs.
    let t = Trial::new("case5");
    let real = if cfg!(target_os = "macos") {
        "realhome/Library/Application Support/Yori"
    } else {
        "realhome/.local/state/yori"
    };
    let env = full_trial(&t, &[("YORI_APP_HOME", t.path(real).display().to_string())]);
    let (ok, said) = t.install(&t.path("bin"), &env, true);
    assert!(!ok && said.contains("YORI_APP_HOME ("), "{said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
}

#[test]
fn a_trial_folder_through_a_link_then_dot_dot_into_a_real_place_is_refused() {
    // `link2` points into the real ~/.local/share/sub, so
    // `link2/../x` is the real ~/.local/share/x (or ~/Applications/x).
    let t = Trial::new("case9");
    let (name, under) = if cfg!(target_os = "macos") {
        ("YORI_APPS_DIR", "realhome/Applications/sub")
    } else {
        ("XDG_DATA_HOME", "realhome/.local/share/sub")
    };
    std::fs::create_dir_all(t.path(under)).unwrap();
    std::os::unix::fs::symlink(t.path(under), t.path("link2")).unwrap();
    let env = full_trial(&t, &[(name, t.path("link2/../x").display().to_string())]);
    let (ok, said) = t.install(&t.path("bin"), &env, true);
    assert!(!ok && said.contains(&format!("{name} (")) && said.contains("is inside the real"), "{said}");
    assert!(!t.path(under).parent().unwrap().join("x").exists(), "nothing written there: {said}");
    assert!(!t.path("bin").exists(), "nothing installed: {said}");
}

#[test]
fn a_trial_folder_that_is_the_home_itself_is_refused() {
    // XDG_DATA_HOME=$HOME.
    let t = Trial::new("case10");
    let name = if cfg!(target_os = "macos") { "YORI_APPS_DIR" } else { "XDG_DATA_HOME" };
    let env = full_trial(&t, &[(name, t.path("realhome").display().to_string())]);
    let (ok, said) = t.install(&t.path("bin"), &env, true);
    assert!(!ok && said.contains("is the real home"), "{said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
}

#[test]
fn a_trial_folder_that_links_to_the_real_bin_is_refused() {
    // A scratch-looking folder that is the real one.
    let t = Trial::new("case8");
    std::fs::create_dir_all(t.path("realhome/.local/bin")).unwrap();
    std::os::unix::fs::symlink(t.path("realhome/.local/bin"), t.path("link")).unwrap();
    let (ok, said) = t.install(&t.path("link"), &full_trial(&t, &[]), true);
    assert!(!ok && said.contains("the install folder ("), "{said}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
}

#[test]
fn an_install_said_real_goes_where_it_is_told_without_touching_agent_files() {
    // Outside the defaults and naming nothing, as a trial would be refused.
    // Agent setup is owned by the daemon and `yori setup-agents`, not `yori-app-install`.
    let t = Trial::new("real");
    std::fs::create_dir_all(t.path("realhome/.gemini")).unwrap();
    let (ok, said) = t.install_with(Path::new("/usr/bin/true"), &["--real"], &t.path("bin"), &[], true);
    assert!(ok, "{said}");
    assert!(t.path("bin/yori-app").is_file() || t.path("realhome/Applications/Yori.app").is_dir(), "{said}");
    assert!(
        !t.path("realhome/.gemini/GEMINI.md").exists(),
        "yori-app-install leaves agent files to the daemon / yori setup-agents: {said}"
    );
    let (ok, said) = t.install_with(Path::new("/usr/bin/true"), &["--real"], Path::new("bin"), &[], true);
    assert!(!ok && said.contains("a relative folder"), "still no relative folder: {said}");
}

#[test]
fn the_bundle_subcommand_builds_a_portable_app_bundle() {
    let t = Trial::new("portable-cli");
    let app = t.path("built-app");
    let yori = t.path("built-yori");
    let out = t.path("out");
    std::fs::write(&app, "app-bytes").unwrap();
    std::fs::write(&yori, "yori-bytes").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_yori-app-install"))
        .args(["bundle"])
        .args([&app, &yori, &out])
        .env_clear()
        .env("HOME", t.path("realhome"))
        .output()
        .expect("running yori-app-install bundle");
    let said = String::from_utf8_lossy(&result.stdout).into_owned() + &String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{said}");
    let contents = out.join("Yori.app/Contents");
    assert_eq!(std::fs::read_to_string(contents.join("MacOS/yori-app")).unwrap(), "app-bytes");
    assert_eq!(std::fs::read_to_string(contents.join("MacOS/yori")).unwrap(), "yori-bytes");
    let plist = std::fs::read_to_string(contents.join("Info.plist")).unwrap();
    assert!(!plist.contains("LSEnvironment"), "{plist}");
    assert!(contents.join("Resources/Yori.icns").is_file());
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
}

#[test]
fn the_linux_package_subcommands_stage_and_render_metadata() {
    let t = Trial::new("linux-pkg-cli");
    let app = t.path("built-app");
    let yori = t.path("built-yori");
    let out = t.path("out");
    std::fs::write(&app, "app-bytes").unwrap();
    std::fs::write(&yori, "yori-bytes").unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_yori-app-install"))
            .args(args)
            .env_clear()
            .env("HOME", t.path("realhome"))
            .output()
            .expect("running yori-app-install")
    };

    let staged = run(&["stage-linux", app.to_str().unwrap(), yori.to_str().unwrap(), out.to_str().unwrap()]);
    assert!(staged.status.success(), "{}", String::from_utf8_lossy(&staged.stderr));
    assert_eq!(std::fs::read_to_string(out.join("usr/bin/yori-app")).unwrap(), "app-bytes");
    assert_eq!(std::fs::read_to_string(out.join("usr/bin/yori")).unwrap(), "yori-bytes");
    assert!(out.join("usr/share/applications/yori.desktop").is_file());
    assert!(out.join("usr/share/icons/hicolor/scalable/apps/yori.svg").is_file());

    let deb = run(&["deb-control", "x86_64", "12345", "2.39"]);
    assert!(deb.status.success(), "{}", String::from_utf8_lossy(&deb.stderr));
    let deb_out = String::from_utf8_lossy(&deb.stdout);
    assert!(deb_out.contains("Architecture: amd64\n") && deb_out.contains("Installed-Size: 12345\n"), "{deb_out}");

    let rpm = run(&["rpm-spec", out.to_str().unwrap(), t.root.to_str().unwrap()]);
    assert!(rpm.status.success(), "{}", String::from_utf8_lossy(&rpm.stderr));
    let rpm_out = String::from_utf8_lossy(&rpm.stdout);
    assert!(!rpm_out.contains("BuildArch:") && rpm_out.contains("%files\n"), "{rpm_out}");
    assert_eq!(t.written_at_home(), Vec::<PathBuf>::new());
}
