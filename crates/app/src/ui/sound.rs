//! The app's sounds: one backend per
//! platform, here and nowhere else. Playing never waits: on macOS `NSSound`
//! plays by itself, and on Linux `canberra-gtk-play` runs on a thread of
//! its own. A sound the OS doesn't have plays nothing, and says so once.
//!
//! A harness build plays none: the model counts them (`state`'s `sounds`).
//! Only the command its test names (`YORI_TEST_SOUND_PLAYER`, an absolute
//! path, run with the sound's name) is ever run, on any platform, so a
//! check can hear what the app asked for without a sound reaching the
//! desktop (as `YORI_TEST_NOTIFY_SEND` is for notifications).

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::PathBuf;

/// The harness's stand-in sound player (only a harness build reads it).
pub const TEST_SOUND_PLAYER: &str = "YORI_TEST_SOUND_PLAYER";

/// How sounds are played, as [`choose`] picks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Counted by the model, never played (a harness build).
    Counted,
    /// A harness build's stand-in, run as `<program> <name>`.
    StandIn(PathBuf),
    /// The OS's own: `NSSound` on macOS, `canberra-gtk-play` elsewhere.
    System,
}

/// Which way sounds are played: in a harness build only its stand-in
/// (`stand_in`, an absolute path), else counted; otherwise the OS's own.
pub fn choose(harness: bool, stand_in: Option<OsString>) -> Choice {
    if !harness {
        return Choice::System;
    }
    match stand_in.map(PathBuf::from).filter(|p| p.is_absolute()) {
        Some(program) => Choice::StandIn(program),
        None => Choice::Counted,
    }
}

/// Plays the app's sounds by name.
pub struct Sound {
    choice: Choice,
    /// Names already said to be missing (each said once).
    missing: BTreeSet<String>,
    /// Each sound played, kept while the app runs, so none is let go
    /// while it plays (`NSSound` stops a sound it frees).
    #[cfg(target_os = "macos")]
    playing: std::collections::BTreeMap<String, objc2::rc::Retained<objc2_app_kit::NSSound>>,
}

impl Default for Sound {
    fn default() -> Sound {
        Sound::new(choose(cfg!(feature = "harness"), std::env::var_os(TEST_SOUND_PLAYER)))
    }
}

impl Sound {
    fn new(choice: Choice) -> Sound {
        Sound {
            choice,
            missing: BTreeSet::new(),
            #[cfg(target_os = "macos")]
            playing: Default::default(),
        }
    }

    /// How it plays, as `state` says it (`sounds.plays_with`): `"system"`,
    /// `"stand-in"` or `"harness"` (counted only).
    pub fn plays_with(&self) -> &'static str {
        match self.choice {
            Choice::System => "system",
            Choice::StandIn(_) => "stand-in",
            Choice::Counted => "harness",
        }
    }

    /// Play the sound `name`, without waiting for it.
    pub fn play(&mut self, name: &str) {
        let result = match &self.choice {
            Choice::Counted => Ok(()),
            Choice::StandIn(program) => run(std::process::Command::new(program).arg(name), "the stand-in"),
            Choice::System => self.play_system(name),
        };
        if let Err(why) = result
            && self.missing.insert(name.to_string())
        {
            eprintln!("yori-app: the sound {name:?}: {why}");
        }
    }

    /// macOS: a system sound by name (`/System/Library/Sounds`, and the
    /// person's own in `~/Library/Sounds`), at the alert volume.
    #[cfg(target_os = "macos")]
    fn play_system(&mut self, name: &str) -> Result<(), String> {
        use objc2_app_kit::NSSound;
        use objc2_foundation::NSString;
        let sound = match self.playing.get(name) {
            Some(sound) => sound.clone(),
            None => {
                let sound = NSSound::soundNamed(&NSString::from_str(name)).ok_or("macOS has no sound by that name")?;
                self.playing.insert(name.to_string(), sound.clone());
                sound
            }
        };
        // Already playing (two bells close together): heard again from the start.
        if sound.isPlaying() {
            sound.stop();
        }
        sound.play();
        Ok(())
    }

    /// Windows: play the system alert beep (`MessageBeep(MB_OK)`).
    #[cfg(windows)]
    fn play_system(&mut self, _name: &str) -> Result<(), String> {
        use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
        use windows_sys::Win32::UI::WindowsAndMessaging::MB_OK;
        // SAFETY: `MessageBeep` takes a standard system-sound flag.
        unsafe {
            MessageBeep(MB_OK);
        }
        Ok(())
    }

    /// Linux: a freedesktop sound-theme event, by `canberra-gtk-play` when
    /// it is on `PATH`, else nothing.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn play_system(&mut self, name: &str) -> Result<(), String> {
        run(std::process::Command::new("canberra-gtk-play").arg(format!("--id={name}")), "canberra-gtk-play").map_err(
            |why| match why.as_str() {
                "not found" => "canberra-gtk-play isn't installed, so no sound plays".to_string(),
                _ => why,
            },
        )
    }
}

/// Run `command` with no input or output, reaped on a thread of its own so
/// the window never waits for it.
fn run(command: &mut std::process::Command, what: &str) -> Result<(), String> {
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let mut child = command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "not found".to_string(),
        _ => format!("couldn't run {what}: {e}"),
    })?;
    std::thread::Builder::new()
        .name("yori-app-sound".into())
        .spawn(move || {
            let _ = child.wait();
        })
        .map(drop)
        .map_err(|e| format!("couldn't wait for {what}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_harness_build_plays_only_through_its_stand_in_and_a_shipped_one_through_the_os() {
        assert_eq!(choose(false, Some("/s/player".into())), Choice::System, "a shipped build never reads it");
        assert_eq!(choose(true, Some("/s/player".into())), Choice::StandIn("/s/player".into()));
        assert_eq!(choose(true, Some("player".into())), Choice::Counted, "never one found by a relative path");
        assert_eq!(choose(true, None), Choice::Counted);
        assert_eq!(Sound::new(Choice::Counted).plays_with(), "harness");
    }

    #[test]
    fn the_stand_in_is_run_with_the_sounds_name() {
        let dir = std::env::temp_dir().join(format!("yori-sound-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("heard");
        let player = dir.join("player");
        std::fs::write(&player, format!("#!/bin/sh\necho \"$1\" >> '{}'\n", out.display())).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&player, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut sound = Sound::new(Choice::StandIn(player));
        assert_eq!(sound.plays_with(), "stand-in");
        sound.play("Glass");
        let begun = std::time::Instant::now();
        while std::fs::read_to_string(&out).unwrap_or_default() != "Glass\n" {
            assert!(begun.elapsed() < std::time::Duration::from_secs(10), "the stand-in never heard it");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
