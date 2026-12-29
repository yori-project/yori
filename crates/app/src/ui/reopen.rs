//! "Reopen Yori": the app saves its layout and quits as
//! on any quit, and the installed app is started in its place, to run the
//! build an update installed. Every terminal keeps running in its daemon,
//! and the new app reattaches them as after any reopen.
//!
//! The installed app is the one this app was started from, by its path:
//! an install swaps the new build in at the same path (`install`). On
//! Linux that is `yori-app` itself, started with this app's environment
//! (its launcher's `YORI_APP_YORI` with it). On macOS, where this app
//! runs from `Yori.app`, the bundle is opened as a new instance (`open
//! -n`), so the OS gives it the bundle's own environment; the homes this
//! app was given (`YORI_HOME`, `YORI_APP_HOME`, `YORI_CONFIG_HOME`) are
//! passed on, so a trial in scratch folders reopens in them.
//!
//! It is started only once this app has saved its layout and closed its
//! automation socket ([`Reopen::start_if_asked`], the last thing `run`
//! does), since an app started while another answers there only brings
//! that one's window forward and ends. It is started apart from this process, which then exits.
//!
//! A harness build starts nothing and doesn't quit: it counts the asks
//! (`state`'s `reopens`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The homes passed on to a bundle opened by the OS.
const HOMES: [&str; 3] = ["YORI_HOME", "YORI_APP_HOME", "YORI_CONFIG_HOME"];

/// Reopening, and how often it was asked for.
#[derive(Debug, Default)]
pub struct Reopen {
    /// Where this app was started from, as it was at launch: asked later,
    /// Linux names a binary an install has replaced "(deleted)".
    exe: Option<PathBuf>,
    /// Times a reopen was asked for since the app opened: "Reopen Yori"
    /// clicked, or "Update all" ended with this machine updated.
    pub asked: u64,
    /// The app quits to be reopened.
    pending: bool,
}

impl Reopen {
    /// For the app started from `exe`.
    pub fn new(exe: Option<&Path>) -> Reopen {
        Reopen { exe: exe.map(Path::to_path_buf), asked: 0, pending: false }
    }

    /// A reopen was asked for: whether the app should quit now, to be
    /// reopened. Never in a harness build, which only counts.
    pub fn ask(&mut self) -> bool {
        self.asked += 1;
        self.pending = !cfg!(feature = "harness");
        self.pending
    }

    /// The quit it was to follow was refused: the next one is a plain quit.
    pub fn forget(&mut self) {
        self.pending = false;
    }

    /// Start the installed app, if the app quit to be reopened. Why it
    /// couldn't be, if it couldn't.
    pub fn start_if_asked(&self) -> Result<(), String> {
        if !self.pending {
            return Ok(());
        }
        let exe = self.exe.as_ref().ok_or("couldn't reopen Yori: where this app was started from isn't known")?;
        let homes = HOMES.iter().filter_map(|name| Some((*name, std::env::var_os(name)?)));
        let argv = command(exe, cfg!(target_os = "macos"), homes);
        crate::bridge::open_apart(&argv).map(drop).map_err(|e| format!("couldn't open Yori again: {e}"))
    }
}

/// What starts the installed app whose binary is at `exe`: on macOS the
/// bundle it is in, opened as a new instance with `homes` passed on;
/// otherwise (and on macOS outside a bundle) the binary itself.
pub fn command<'a>(exe: &Path, macos: bool, homes: impl Iterator<Item = (&'a str, OsString)>) -> Vec<String> {
    let Some(bundle) = bundle_of(exe).filter(|_| macos) else {
        return vec![exe.display().to_string()];
    };
    let mut argv = vec!["open".to_string(), "-n".to_string()];
    for (name, value) in homes {
        argv.extend(["--env".to_string(), format!("{name}={}", value.to_string_lossy())]);
    }
    argv.push(bundle.display().to_string());
    argv
}

/// The bundle `exe` is the binary of (`…/Yori.app/Contents/MacOS/yori-app`).
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent().filter(|d| d.ends_with("Contents/MacOS"))?;
    let bundle = macos.parent()?.parent()?;
    (bundle.extension()? == "app").then(|| bundle.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn homes() -> impl Iterator<Item = (&'static str, OsString)> {
        [("YORI_HOME", OsString::from("/s/home")), ("YORI_APP_HOME", OsString::from("/s/app"))].into_iter()
    }

    #[test]
    fn linux_starts_the_installed_binary_itself() {
        let exe = Path::new("/home/sam/.local/bin/yori-app");
        assert_eq!(command(exe, false, homes()), ["/home/sam/.local/bin/yori-app"]);
        // A bundle's path means nothing there.
        let exe = Path::new("/s/Yori.app/Contents/MacOS/yori-app");
        assert_eq!(command(exe, false, homes()), ["/s/Yori.app/Contents/MacOS/yori-app"]);
    }

    #[test]
    fn macos_opens_the_bundle_as_a_new_instance_with_the_homes_passed_on() {
        let exe = Path::new("/Users/sam/Applications/Yori.app/Contents/MacOS/yori-app");
        assert_eq!(
            command(exe, true, homes()),
            [
                "open",
                "-n",
                "--env",
                "YORI_HOME=/s/home",
                "--env",
                "YORI_APP_HOME=/s/app",
                "/Users/sam/Applications/Yori.app"
            ]
        );
        assert_eq!(command(exe, true, std::iter::empty()), ["open", "-n", "/Users/sam/Applications/Yori.app"]);
        // Run from a build folder, not a bundle: the binary itself.
        let built = Path::new("/Users/sam/yori/target/debug/yori-app");
        assert_eq!(command(built, true, homes()), ["/Users/sam/yori/target/debug/yori-app"]);
    }

    #[test]
    fn a_harness_build_counts_the_ask_and_never_quits_or_starts_anything() {
        let mut reopen = Reopen::new(None);
        assert_eq!(reopen.ask(), !cfg!(feature = "harness"));
        assert_eq!(reopen.asked, 1);
        if cfg!(feature = "harness") {
            assert_eq!(reopen.start_if_asked(), Ok(()), "nothing pending, nothing started");
        }
    }
}
