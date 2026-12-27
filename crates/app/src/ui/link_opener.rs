//! Opening a link: its target, whatever its scheme,
//! handed as one argument (never through a shell) to the OS's opener on
//! the app's machine, `open` on macOS and `xdg-open` elsewhere, started
//! apart from the app and never waited for. An opener that can't be
//! started is said once in the app's log; nothing is shown.
//!
//! What the system opens a text file with is chosen here too, for whoever
//! starts it.
//!
//! A harness build opens nothing: it counts what it was asked to open
//! (`state`'s `links`). Only the command its test names
//! (`YORI_TEST_LINK_OPENER`, an absolute path, run with the target) is
//! ever run, so a check can see a link opened without a browser opening
//! on the desktop (as `YORI_TEST_SOUND_PLAYER` is for sounds).

use std::ffi::OsString;
use std::path::PathBuf;

/// The harness's stand-in opener (only a harness build reads it).
pub const TEST_LINK_OPENER: &str = "YORI_TEST_LINK_OPENER";

/// The OS's own opener on Unix.
#[cfg(unix)]
const SYSTEM_OPENER: &str = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };

/// What the system opens a text file with: the program and what comes before
/// the file.
const SYSTEM_TEXT_OPENER: &[&str] = if cfg!(target_os = "macos") {
    // The app chosen for text, whatever the file's own kind opens in.
    &["open", "-t"]
} else if cfg!(windows) {
    // The file's own kind may have no program on Windows.
    &["notepad.exe"]
} else {
    &["xdg-open"]
};

/// How links are opened, as [`choose`] picks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Counted, never opened (a harness build).
    Counted,
    /// A harness build's stand-in, run as `<program> <target>`.
    StandIn(PathBuf),
    /// The OS's own opener.
    System,
}

/// Which way links are opened: in a harness build only by its stand-in
/// (`stand_in`, an absolute path), else counted; otherwise by the OS.
pub fn choose(harness: bool, stand_in: Option<OsString>) -> Choice {
    if !harness {
        return Choice::System;
    }
    match stand_in.map(PathBuf::from).filter(|p| p.is_absolute()) {
        Some(program) => Choice::StandIn(program),
        None => Choice::Counted,
    }
}

/// Opens links, and keeps what was done with them for `state`.
pub struct LinkOpener {
    choice: Choice,
    /// Links asked to open since the app opened.
    pub opened: u64,
    /// The last one's target.
    pub last: Option<String>,
    /// The last link "Copy link" put on the clipboard.
    pub copied: Option<String>,
    /// The log has said the opener couldn't be started.
    said: bool,
}

impl Default for LinkOpener {
    fn default() -> LinkOpener {
        LinkOpener::new(choose(cfg!(feature = "harness"), std::env::var_os(TEST_LINK_OPENER)))
    }
}

impl LinkOpener {
    fn new(choice: Choice) -> LinkOpener {
        LinkOpener { choice, opened: 0, last: None, copied: None, said: false }
    }

    /// How it opens, as `state` says it (`links.opens_with`): `"system"`,
    /// `"stand-in"` or `"harness"` (counted only).
    pub fn opens_with(&self) -> &'static str {
        match self.choice {
            Choice::System => "system",
            Choice::StandIn(_) => "stand-in",
            Choice::Counted => "harness",
        }
    }

    /// What to run to open the text file at `path`, or nothing in a harness
    /// build with no stand-in. Counted as a link opened.
    pub fn text_opener(&mut self, path: &str) -> Option<Vec<String>> {
        self.count(path);
        let mut argv: Vec<String> = match &self.choice {
            Choice::Counted => return None,
            Choice::StandIn(program) => vec![program.display().to_string()],
            Choice::System => SYSTEM_TEXT_OPENER.iter().map(|arg| arg.to_string()).collect(),
        };
        argv.push(path.to_string());
        Some(argv)
    }

    fn count(&mut self, target: &str) {
        self.opened += 1;
        self.last = Some(target.to_string());
    }

    /// Record a link opened inside Yori's embedded browser for automation `state`.
    pub fn record_opened(&mut self, target: &str) {
        self.count(target);
    }

    /// Open `target`, without waiting for it.
    pub fn open(&mut self, target: &str) {
        self.count(target);
        let result = match &self.choice {
            Choice::Counted => return,
            Choice::StandIn(program) => open_with(program.display().to_string(), target),
            Choice::System => open_system(target),
        };
        if let Err(why) = result
            && !std::mem::replace(&mut self.said, true)
        {
            eprintln!("yori-app: {why}");
        }
    }
}

/// Open `target` with `program`, apart from the app.
fn open_with(program: String, target: &str) -> Result<(), String> {
    crate::bridge::open_apart(&[program, target.to_string()])
        .map(drop)
        .map_err(|e| format!("couldn't open the link: {e}"))
}

#[cfg(unix)]
fn open_system(target: &str) -> Result<(), String> {
    open_with(SYSTEM_OPENER.to_string(), target)
}

#[cfg(windows)]
fn open_system(target: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = std::ffi::OsStr::new("open").encode_wide().chain(std::iter::once(0)).collect();
    let target_w: Vec<u16> = std::ffi::OsStr::new(target).encode_wide().chain(std::iter::once(0)).collect();
    std::thread::Builder::new()
        .name("yori-link".into())
        .spawn(move || {
            // SAFETY: NUL-terminated UTF-16 verb and target; never invokes cmd.exe.
            unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    verb.as_ptr(),
                    target_w.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    SW_SHOWNORMAL,
                );
            }
        })
        .map(drop)
        .map_err(|e| format!("couldn't open the link: {e}"))
}

#[cfg(not(any(unix, windows)))]
fn open_system(_target: &str) -> Result<(), String> {
    Err("opening links isn't supported on this platform".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_harness_build_opens_only_through_its_stand_in_and_a_shipped_one_through_the_os() {
        assert_eq!(choose(false, Some("/s/opener".into())), Choice::System, "a shipped build never reads it");
        assert_eq!(choose(true, Some("/s/opener".into())), Choice::StandIn("/s/opener".into()));
        assert_eq!(choose(true, Some("opener".into())), Choice::Counted, "never one found by a relative path");
        assert_eq!(choose(true, None), Choice::Counted);
        let mut counted = LinkOpener::new(Choice::Counted);
        counted.open("https://example.com/a");
        assert_eq!((counted.opened, counted.last.as_deref()), (1, Some("https://example.com/a")));
        assert_eq!(counted.opens_with(), "harness");
    }

    #[test]
    fn a_text_file_is_opened_by_the_system_and_in_a_harness_build_only_by_its_stand_in() {
        const FILE: &str = "/cfg/languages/ja.toml";
        let mut system = LinkOpener::new(Choice::System);
        assert_eq!(
            system.text_opener(FILE),
            Some([SYSTEM_TEXT_OPENER, &[FILE]].concat().iter().map(|arg| arg.to_string()).collect())
        );
        let mut stand_in = LinkOpener::new(Choice::StandIn("/s/opener".into()));
        assert_eq!(stand_in.text_opener(FILE), Some(vec!["/s/opener".into(), FILE.into()]));
        let mut counted = LinkOpener::new(Choice::Counted);
        assert_eq!(counted.text_opener(FILE), None);
        assert_eq!((counted.opened, counted.last.as_deref()), (1, Some(FILE)));
    }

    #[test]
    fn the_stand_in_is_given_the_target_as_one_argument() {
        let dir = std::env::temp_dir().join(format!("yori-link-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("opened");
        let opener = dir.join("opener");
        std::fs::write(&opener, format!("#!/bin/sh\necho \"$#:$1\" >> '{}'\n", out.display())).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&opener, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut links = LinkOpener::new(Choice::StandIn(opener));
        assert_eq!(links.opens_with(), "stand-in");
        let target = "x-test:a b;$(touch no)";
        links.open(target);
        let begun = std::time::Instant::now();
        while std::fs::read_to_string(&out).unwrap_or_default() != format!("1:{target}\n") {
            assert!(begun.elapsed() < std::time::Duration::from_secs(10), "the stand-in was never given it");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!dir.join("no").exists() && !std::path::Path::new("no").exists(), "never through a shell");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
