//! Where an install goes besides the install folder, and refusing an
//! install that would mix a trial with the person's real setup.
//!
//! Whether an install is a **trial**, and whether a trial's folders keep
//! clear of the real ones, is the one rule every install of Yori follows
//! (`yori-install-folders`): the app passes its own folders as data. A
//! trial must give `YORI_APP_HOME`, and `XDG_DATA_HOME` on Linux or
//! `YORI_APPS_DIR` on macOS, as absolute folders; and none of them, nor the
//! install folder, nor `YORI_CONFIG_HOME` when given (an install doesn't
//! write it, but a trial app started after it writes its settings there),
//! may be at or inside one of the app's real default folders, or be or
//! hold a real home. Otherwise nothing is installed: a trial would
//! overwrite the real launcher or bundle, or ask the real app whether it
//! runs. `YORI_HOME` is `yori`'s, which checks it itself; a moved one still
//! makes the install a trial. Every variable here set but empty counts as
//! unset. Said real (`--real`), the install goes where it is told with no
//! trial rule, a relative folder still refused.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use yori_install_folders::check::{Asked, Install, Verdict, check};
use yori_install_folders::folder::{Folder, Given, InATrial, RealDefault, WhenEmpty};

/// Where an install puts what isn't in the install folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// The XDG data folder: Linux's launcher and icons (empty on macOS).
    pub data_dir: PathBuf,
    /// The folder for `Yori.app` on macOS (empty on Linux).
    pub apps_dir: PathBuf,
    /// The app's state folder, whose socket says whether it runs.
    pub app_home: PathBuf,
    /// True when installing into scratch/trial paths rather than the user's real home.
    pub trial: bool,
}

/// The platform an install is for, which decides the places it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// `Yori.app` in the apps folder.
    Mac,
    /// The binary beside `yori`, a launcher and icons in the data folder.
    Linux,
}

impl Platform {
    /// The platform this was built for.
    pub fn current() -> Platform {
        if cfg!(target_os = "macos") { Platform::Mac } else { Platform::Linux }
    }
}

/// The places for an install into `bin_dir`, from the environment `var`
/// gives, for this user, or why nothing may be installed (in words for the
/// person, naming what to set). `asked` says whether the person said the
/// folders given are their real ones.
pub fn places(
    var: impl Fn(&str) -> Option<OsString>,
    bin_dir: &Path,
    platform: Platform,
    asked: Asked,
) -> Result<Places, String> {
    places_for(var, bin_dir, platform, yori_install_folders::real_home::real_home(), asked)
}

/// [`places`], for the user whose real home is `real_home`.
pub fn places_for(
    var: impl Fn(&str) -> Option<OsString>,
    bin_dir: &Path,
    platform: Platform,
    real_home: Option<PathBuf>,
    asked: Asked,
) -> Result<Places, String> {
    let verdict = check(&install_of(&var, bin_dir, platform, real_home), asked).map_err(|r| r.to_string())?;
    let get = |name: &str| var(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    // A trial names every folder below, and the check refuses a real
    // install that leaves one to its default with no absolute HOME.
    let home = || get("HOME").filter(|h| h.is_absolute()).expect("the check found an absolute HOME for the defaults");
    // Only this platform's: the other stays empty.
    let (mut data_dir, mut apps_dir) = (PathBuf::new(), PathBuf::new());
    match platform {
        Platform::Linux => data_dir = get("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share")),
        Platform::Mac => apps_dir = get("YORI_APPS_DIR").unwrap_or_else(|| home().join("Applications")),
    }
    // As the app finds its own (`paths::Paths::from_env`).
    let app_home = match get("YORI_APP_HOME") {
        Some(dir) => dir,
        None => match platform {
            Platform::Mac => home().join("Library/Application Support/Yori"),
            Platform::Linux => match get("XDG_STATE_HOME") {
                Some(state) => state.join("yori"),
                None => home().join(".local/state/yori"),
            },
        },
    };
    Ok(Places { data_dir, apps_dir, app_home, trial: verdict == Verdict::Trial })
}

/// The app's folders, as the shared rule takes them: where the app goes
/// (`XDG_DATA_HOME` or `YORI_APPS_DIR`), its state folder and its settings.
fn install_of(
    var: &impl Fn(&str) -> Option<OsString>,
    bin_dir: &Path,
    platform: Platform,
    real_home: Option<PathBuf>,
) -> Install {
    let given = |name: &str| Given::of(var(name));
    let folder = |name, in_a_trial, default, how_to_set| Folder {
        name,
        given: given(name),
        when_empty: WhenEmpty::Unset,
        in_a_trial,
        default,
        how_to_set,
    };
    let (app, state) = match platform {
        Platform::Mac => (
            folder("YORI_APPS_DIR", InATrial::MustBeNamed, RealDefault::UnderHome("Applications"), Some(APPS_DIR_HOW)),
            RealDefault::UnderHome("Library/Application Support/Yori"),
        ),
        Platform::Linux => (
            folder("XDG_DATA_HOME", InATrial::MustBeNamed, RealDefault::UnderHome(".local/share"), None),
            under_xdg(given("XDG_STATE_HOME"), ".local/state/yori"),
        ),
    };
    let config = under_xdg(given("XDG_CONFIG_HOME"), ".config/yori");
    Install {
        home: given("HOME"),
        real_home,
        install_folder: bin_dir.to_path_buf(),
        yori_home: given("YORI_HOME"),
        folders: vec![
            app,
            folder("YORI_APP_HOME", InATrial::MustBeNamed, state, None),
            folder("YORI_CONFIG_HOME", InATrial::CheckedWhenGiven, config, None),
        ],
    }
}

/// How the justfile sets `YORI_APPS_DIR`, said when a trial must give it.
const APPS_DIR_HOW: &str = " (`just apps_dir=<folder>` sets YORI_APPS_DIR)";

/// `yori` under the XDG folder `variable` names, else `or_under_home`
/// under a home (`$XDG_STATE_HOME/yori`, else `~/.local/state/yori`).
fn under_xdg(variable: Given, or_under_home: &'static str) -> RealDefault {
    RealDefault::UnderVariable { variable, below: "yori", or_under_home }
}

#[cfg(test)]
mod tests;
