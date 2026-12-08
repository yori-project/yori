//! Where the app keeps things: the daemon's home
//! (`YORI_HOME`), the app's own state (`YORI_APP_HOME`: `app.sock`,
//! `layout.json`) and the config folder (`YORI_CONFIG_HOME`:
//! `settings.toml`, `keys.toml`, `themes/`). Tests set all three to
//! scratch folders.
//!
//! And which `yori` the app starts the daemon with: the one its launcher or
//! bundle names in `YORI_APP_YORI`, else `YORI_BIN`, read once at launch;
//! neither is passed on to anything the app starts, so they never reach the
//! daemon or its terminals.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The variable the installed launcher (Linux) and bundle (macOS) set to
/// the `yori` installed with the app. Only the app reads it.
pub const APP_YORI: &str = "YORI_APP_YORI";

/// How the app reaches the daemon of `yori_home`, from its environment
/// `env`: the `yori` named by [`APP_YORI`], else by `YORI_BIN` (whichever
/// is a file now; neither: the client crate looks further), and `env`
/// without those two for everything it starts; its dials of other
/// machines saying and hearing what `dials` gives ([`app_dials`]).
pub fn client_options(
    yori_home: &Path,
    env: impl IntoIterator<Item = (OsString, OsString)>,
    dials: yori_client::Dials,
) -> yori_client::Options {
    let env: Vec<(OsString, OsString)> = env.into_iter().collect();
    let named = |name: &str| {
        env.iter().find(|(k, _)| k == name).map(|(_, v)| PathBuf::from(v)).filter(|p| p.is_absolute() && p.is_file())
    };
    let mut options = yori_client::Options::new(yori_home);
    options.yori = named(APP_YORI).or_else(|| named("YORI_BIN"));
    options.env = Some(env.into_iter().filter(|(k, _)| k != APP_YORI && k != "YORI_BIN").collect());
    options.dials = dials;
    options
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

impl Paths {
    /// From the environment.
    pub fn from_env() -> Paths {
        let home = env_path("HOME");
        let under_home = |rest: &str| home.as_ref().map(|h| h.join(rest)).unwrap_or_else(|| PathBuf::from(rest));
        let yori_home = env_path("YORI_HOME").unwrap_or_else(|| under_home(".yori"));
        let app_home = env_path("YORI_APP_HOME").unwrap_or_else(|| {
            if cfg!(target_os = "macos") {
                under_home("Library/Application Support/Yori")
            } else {
                // Elsewhere the XDG state folder.
                env_path("XDG_STATE_HOME").map(|p| p.join("yori")).unwrap_or_else(|| under_home(".local/state/yori"))
            }
        });
        let config = env_path("YORI_CONFIG_HOME").unwrap_or_else(|| {
            env_path("XDG_CONFIG_HOME").map(|p| p.join("yori")).unwrap_or_else(|| under_home(".config/yori"))
        });
        Paths { yori_home, app_home, config, home }
    }

    /// The automation socket.
    pub fn socket(&self) -> PathBuf {
        self.app_home.join("app.sock")
    }

    /// The saved layout.
    pub fn layout(&self) -> PathBuf {
        self.app_home.join("layout.json")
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
        let env = pairs(&[("PATH", Path::new("/usr/bin")), (APP_YORI, &installed), ("YORI_BIN", &other)]);
        let options = client_options(Path::new("/tmp/h"), env, yori_client::Dials::default());
        assert_eq!(options.yori.as_deref(), Some(installed.as_path()));
        let passed: Vec<OsString> = options.env.unwrap().into_iter().map(|(k, _)| k).collect();
        assert_eq!(passed, [OsString::from("PATH")], "YORI_BIN and YORI_APP_YORI never reach the daemon");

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
}
