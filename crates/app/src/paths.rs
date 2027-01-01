//! Where the app keeps things: the daemon's home
//! (`YORI_HOME`), the app's own state (`YORI_APP_HOME`: `app.sock`,
//! `window-state.json`) and the config folder (`YORI_CONFIG_HOME`:
//! `settings.toml`, `keys.toml`, `themes/`). Tests set all three to
//! scratch folders.
//!
//! And which `yori` the app starts the daemon with: the one its launcher or
//! bundle names in `YORI_APP_YORI`, else `YORI_BIN`, else a `yori` bundled
//! beside `yori-app` inside `Yori.app/Contents/MacOS/`, read once at launch;
//! neither variable is passed on to anything the app starts, so they never
//! reach the daemon or its terminals.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The variable the installed launcher (Linux) and bundle (macOS) set to
/// the `yori` installed with the app. Only the app reads it.
pub const APP_YORI: &str = "YORI_APP_YORI";

/// What a desktop gives the program it starts to bring that one's window
/// forward, on Wayland and on X11: never for what the program starts itself.
pub const LAUNCH_TOKENS: [&str; 2] = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"];

/// Environment variable that forces remote-only (daemonless) mode on Unix for
/// testing and scenarios. On Windows, remote-only mode is always the default.
pub const REMOTE_ONLY_ENV: &str = "YORI_REMOTE_ONLY";

/// Whether this app runs in remote-only (daemonless) mode: true on Windows,
/// or when `YORI_REMOTE_ONLY` is set to `1` or `true`.
pub fn remote_only_mode() -> bool {
    if cfg!(windows) {
        return true;
    }
    std::env::var(REMOTE_ONLY_ENV)
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

/// How the app reaches the daemon of `yori_home`, from its environment
/// `env`: the `yori` named by [`APP_YORI`], else by `YORI_BIN`, else a
/// `yori` bundled beside this executable inside `Contents/MacOS/`
/// (whichever is a file now; none: the client crate looks further), and
/// `env` without those two variables and [`LAUNCH_TOKENS`] for everything it
/// starts; its dials of other machines saying and hearing what `dials` gives
/// ([`app_dials`]).
pub fn client_options(
    yori_home: &Path,
    env: impl IntoIterator<Item = (OsString, OsString)>,
    dials: yori_client::Dials,
) -> yori_client::Options {
    let exe = std::env::current_exe().ok();
    client_options_with_exe(yori_home, env, dials, exe.as_deref())
}

fn client_options_with_exe(
    yori_home: &Path,
    env: impl IntoIterator<Item = (OsString, OsString)>,
    dials: yori_client::Dials,
    exe: Option<&Path>,
) -> yori_client::Options {
    let env: Vec<(OsString, OsString)> = env.into_iter().collect();
    let named = |name: &str| {
        env.iter().find(|(k, _)| k == name).map(|(_, v)| PathBuf::from(v)).filter(|p| p.is_absolute() && p.is_file())
    };
    let mut options = yori_client::Options::new(yori_home);
    options.yori = named(APP_YORI).or_else(|| named("YORI_BIN")).or_else(|| exe.and_then(bundled_yori));
    let kept_back = |name: &OsString| [APP_YORI, "YORI_BIN"].iter().chain(&LAUNCH_TOKENS).any(|kept| name == kept);
    options.env = Some(env.into_iter().filter(|(k, _)| !kept_back(k)).collect());
    options.dials = dials;
    options
}

/// A `yori` binary packaged beside `exe` inside a macOS `.app` bundle's
/// `Contents/MacOS/` folder, so a portable `.dmg` bundle needs no
/// machine-specific path in its `Info.plist`.
fn bundled_yori(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    if macos.file_name()? != "MacOS" || contents.file_name()? != "Contents" {
        return None;
    }
    let yori = macos.join("yori");
    (yori.is_absolute() && yori.is_file()).then_some(yori)
}

/// What the app's dials of other machines say goes to its log (stderr),
/// with the process's one hearing of its networks: made once, as the app
/// starts.
pub fn app_dials() -> yori_client::Dials {
    yori_client::Dials::of_this_process(std::sync::Arc::new(|line| eprintln!("{line}")))
}

/// The app's folders.
#[derive(Debug, Clone)]
pub struct Paths {
    /// The daemon's home.
    pub yori_home: PathBuf,
    /// The app's own state.
    pub app_home: PathBuf,
    /// Settings, keys and themes.
    pub config: PathBuf,
    /// The person's home folder, where new sessions start.
    pub home: Option<PathBuf>,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Resolve [`Paths`] for the given OS flags and environment lookup.
/// On Windows: `%LOCALAPPDATA%\Yori\home`, `%LOCALAPPDATA%\Yori\state`,
/// and `%APPDATA%\Yori`, with `YORI_HOME` / `YORI_APP_HOME` / `YORI_CONFIG_HOME`
/// overrides taking precedence.
pub(crate) fn resolve_paths(windows: bool, macos: bool, env: impl Fn(&str) -> Option<PathBuf>) -> Paths {
    let home = if windows { env("USERPROFILE").or_else(|| env("HOME")) } else { env("HOME") };
    let under_home = |rest: &str| home.as_ref().map(|h| h.join(rest)).unwrap_or_else(|| PathBuf::from(rest));
    if windows {
        let local_app = env("LOCALAPPDATA").map(|p| p.join("Yori"));
        let roaming = env("APPDATA").map(|p| p.join("Yori"));
        let yori_home = env("YORI_HOME")
            .or_else(|| local_app.as_ref().map(|p| p.join("home")))
            .unwrap_or_else(|| under_home(".yori"));
        let app_home = env("YORI_APP_HOME")
            .or_else(|| local_app.as_ref().map(|p| p.join("state")))
            .unwrap_or_else(|| under_home(".yori/state"));
        let config = env("YORI_CONFIG_HOME").or(roaming).unwrap_or_else(|| under_home(".config/yori"));
        return Paths { yori_home, app_home, config, home };
    }
    let yori_home = env("YORI_HOME").unwrap_or_else(|| under_home(".yori"));
    let app_home = env("YORI_APP_HOME").unwrap_or_else(|| {
        if macos {
            under_home("Library/Application Support/Yori")
        } else {
            env("XDG_STATE_HOME").map(|p| p.join("yori")).unwrap_or_else(|| under_home(".local/state/yori"))
        }
    });
    let config = env("YORI_CONFIG_HOME").unwrap_or_else(|| {
        env("XDG_CONFIG_HOME").map(|p| p.join("yori")).unwrap_or_else(|| under_home(".config/yori"))
    });
    Paths { yori_home, app_home, config, home }
}

impl Paths {
    /// From the environment.
    pub fn from_env() -> Paths {
        resolve_paths(cfg!(windows), cfg!(target_os = "macos"), env_path)
    }

    /// The automation socket.
    pub fn socket(&self) -> PathBuf {
        self.app_home.join("app.sock")
    }

    /// The usage report's file.
    pub fn usage(&self) -> PathBuf {
        self.app_home.join("usage.json")
    }

    /// Make the app's state folder, private to this user (0700).
    pub fn make_app_home(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.app_home)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&self.app_home, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }

    /// Read a file in the config folder, if it's there.
    pub fn read_config(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.config.join(name)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(list: &[(&str, &Path)]) -> Vec<(OsString, OsString)> {
        list.iter().map(|(k, v)| (OsString::from(k), v.as_os_str().to_os_string())).collect()
    }

    #[test]
    fn the_launchers_yori_comes_first_and_neither_variable_is_passed_on() {
        let dir = std::env::temp_dir().join(format!("yori-paths-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (installed, other) = (dir.join("installed-yori"), dir.join("other-yori"));
        std::fs::write(&installed, "").unwrap();
        std::fs::write(&other, "").unwrap();
        let mut env = pairs(&[("PATH", Path::new("/usr/bin")), (APP_YORI, &installed), ("YORI_BIN", &other)]);
        env.extend(LAUNCH_TOKENS.map(|name| (name.into(), "one launch's".into())));
        let options = client_options(Path::new("/tmp/h"), env, yori_client::Dials::default());
        assert_eq!(options.yori.as_deref(), Some(installed.as_path()));
        let passed: Vec<OsString> = options.env.unwrap().into_iter().map(|(k, _)| k).collect();
        assert_eq!(
            passed,
            [OsString::from("PATH")],
            "neither YORI_BIN, YORI_APP_YORI nor a launch's token reaches the daemon"
        );

        // YORI_BIN alone, and a name that isn't a file passed over.
        let env = pairs(&[(APP_YORI, &dir.join("missing")), ("YORI_BIN", &other)]);
        assert_eq!(
            client_options(Path::new("/tmp/h"), env, yori_client::Dials::default()).yori.as_deref(),
            Some(other.as_path())
        );
        let env = pairs(&[("YORI_BIN", &dir.join("missing"))]);
        let options = client_options(Path::new("/tmp/h"), env, yori_client::Dials::default());
        assert_eq!(options.yori, None, "the client crate looks further");
        assert_eq!(options.env, Some(Vec::new()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_bundled_yori_is_used_inside_an_app_bundle_after_env_overrides() {
        let dir = std::env::temp_dir().join(format!("yori-paths-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let macos = dir.join("Yori.app/Contents/MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        let app = macos.join("yori-app");
        let bundled = macos.join("yori");
        let other = dir.join("other-yori");
        std::fs::write(&app, "").unwrap();
        std::fs::write(&bundled, "").unwrap();
        std::fs::write(&other, "").unwrap();

        let options = client_options_with_exe(Path::new("/tmp/h"), [], yori_client::Dials::default(), Some(&app));
        assert_eq!(options.yori.as_deref(), Some(bundled.as_path()));

        let env = pairs(&[("YORI_BIN", &other)]);
        let options = client_options_with_exe(Path::new("/tmp/h"), env, yori_client::Dials::default(), Some(&app));
        assert_eq!(options.yori.as_deref(), Some(other.as_path()), "YORI_BIN wins over bundled yori");

        // Outside Contents/MacOS/, a sibling `yori` is ignored.
        let loose_app = dir.join("yori-app");
        let loose_yori = dir.join("yori");
        std::fs::write(&loose_app, "").unwrap();
        std::fs::write(&loose_yori, "").unwrap();
        let options = client_options_with_exe(Path::new("/tmp/h"), [], yori_client::Dials::default(), Some(&loose_app));
        assert_eq!(options.yori, None);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn windows_paths_use_localappdata_and_appdata_and_honor_env_overrides() {
        let win = resolve_paths(true, false, |name| match name {
            "USERPROFILE" => Some(PathBuf::from("C:/Users/sam")),
            "LOCALAPPDATA" => Some(PathBuf::from("C:/Users/sam/AppData/Local")),
            "APPDATA" => Some(PathBuf::from("C:/Users/sam/AppData/Roaming")),
            _ => None,
        });
        assert_eq!(win.yori_home, PathBuf::from("C:/Users/sam/AppData/Local/Yori/home"));
        assert_eq!(win.app_home, PathBuf::from("C:/Users/sam/AppData/Local/Yori/state"));
        assert_eq!(win.config, PathBuf::from("C:/Users/sam/AppData/Roaming/Yori"));
        assert_eq!(win.home, Some(PathBuf::from("C:/Users/sam")));

        let custom = resolve_paths(true, false, |name| match name {
            "YORI_HOME" => Some(PathBuf::from("D:/scratch/home")),
            "YORI_APP_HOME" => Some(PathBuf::from("D:/scratch/state")),
            "YORI_CONFIG_HOME" => Some(PathBuf::from("D:/scratch/cfg")),
            "LOCALAPPDATA" => Some(PathBuf::from("C:/Users/sam/AppData/Local")),
            "APPDATA" => Some(PathBuf::from("C:/Users/sam/AppData/Roaming")),
            _ => None,
        });
        assert_eq!(custom.yori_home, PathBuf::from("D:/scratch/home"));
        assert_eq!(custom.app_home, PathBuf::from("D:/scratch/state"));
        assert_eq!(custom.config, PathBuf::from("D:/scratch/cfg"));
    }
}
