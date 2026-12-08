//! The system sounds the settings tab's sound rows offer, read from where each
//! platform keeps them, once as the app opens. Platform knowledge, so it lives
//! here at the app's edge, next to the one sound backend (`sound.rs`), and
//! reaches the model as names.
//!
//! - **macOS**: each file `NSSound` plays in `/System/Library/Sounds` and
//!   `~/Library/Sounds`, by its stem, as `NSSound::soundNamed` finds it.
//! - **Linux**: each sound file at `sounds/<theme>/<profile>/<file>` under
//!   the XDG data folders, by its stem: a sound event's name, as
//!   `canberra-gtk-play` takes it.
//!
//! Only a name the settings accept (`is_sound`) is listed. The walk goes
//! exactly as deep as the platform keeps sounds and, below the roots,
//! never follows a link to a folder, so it ends whatever is installed; a
//! link to a file is followed and a dangling one skipped. A folder that
//! isn't there lists nothing; one that can't be read whole, or an entry of
//! it whose kind can't be told, lists nothing from it, said once.

use crate::model::settings::is_sound;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// What `NSSound` plays.
const MAC_EXTENSIONS: &[&str] = &["aiff", "aif", "aifc", "caf", "wav", "mp3", "m4a", "snd", "au"];
/// What libcanberra plays from a sound theme.
const THEME_EXTENSIONS: &[&str] = &["oga", "ogg", "wav"];
/// A sound theme's files are two folders down: `<theme>/<profile>/`.
const THEME_DEPTH: usize = 2;
/// The XDG data folders where `XDG_DATA_DIRS` is unset or empty.
const DATA_DIRS: &str = "/usr/local/share:/usr/share";

/// The system sounds by name, as found (the model sorts them and lists
/// each once). Each folder that couldn't be read is said in the log.
pub fn read() -> Vec<String> {
    let env = |key: &str| std::env::var_os(key);
    let folders = if cfg!(target_os = "macos") { mac_folders(env("HOME")) } else { theme_folders(env) };
    let found = find(&folders);
    for why in &found.problems {
        eprintln!("yori-app: the system sounds: {why}");
    }
    found.names
}

/// Where a platform keeps its sounds.
#[derive(Debug, PartialEq)]
struct SoundFolders {
    /// The folders read.
    roots: Vec<PathBuf>,
    /// How many folders down from each root the sound files are.
    depth: usize,
    /// The extensions its player plays, matched in any case.
    extensions: &'static [&'static str],
}

/// What a walk found.
#[derive(Debug, Default, PartialEq)]
struct Found {
    /// Each sound's name, in the order found.
    names: Vec<String>,
    /// Why a folder couldn't be read, one line each.
    problems: Vec<String>,
}

/// macOS: the system's sounds, then the person's own (`home`'s).
fn mac_folders(home: Option<OsString>) -> SoundFolders {
    let mut roots = vec![PathBuf::from("/System/Library/Sounds")];
    roots.extend(home.map(|home| PathBuf::from(home).join("Library/Sounds")));
    SoundFolders { roots, depth: 0, extensions: MAC_EXTENSIONS }
}

/// Linux: `sounds` in `$XDG_DATA_HOME` and in each `$XDG_DATA_DIRS`
/// folder, from the variables `get` reads. An unset or empty variable
/// takes its XDG default, and a relative path in one is ignored, as the
/// XDG base directory rules say.
fn theme_folders(get: impl Fn(&str) -> Option<OsString>) -> SoundFolders {
    let set = |key: &str| get(key).filter(|value| !value.is_empty());
    let data_home = set("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| get("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    let data_dirs = set("XDG_DATA_DIRS").unwrap_or_else(|| DATA_DIRS.into());
    let roots = data_home
        .into_iter()
        .chain(std::env::split_paths(&data_dirs).filter(|path| path.is_absolute()))
        .map(|folder| folder.join("sounds"))
        .collect();
    SoundFolders { roots, depth: THEME_DEPTH, extensions: THEME_EXTENSIONS }
}

/// Every sound in `folders`.
fn find(folders: &SoundFolders) -> Found {
    let mut found = Found::default();
    for root in &folders.roots {
        walk(root, folders.depth, folders.extensions, &mut found);
    }
    found
}

/// The sounds `depth` folders down from `folder` into `found`: real
/// folders only on the way down, files (or links to files) at the end.
fn walk(folder: &Path, depth: usize, extensions: &[&str], found: &mut Found) {
    match std::fs::read_dir(folder) {
        Ok(entries) => take(folder, entries.map(|entry| entry.and_then(Entry::read)), depth, extensions, found),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => found.problems.push(format!("couldn't read {}: {e}", folder.display())),
    }
}

/// One entry of a folder, as the walk tells it.
struct Entry {
    name: OsString,
    path: PathBuf,
    kind: Kind,
}

/// What an entry is to the walk.
#[derive(Debug, PartialEq)]
enum Kind {
    /// A real folder, never a link to one.
    Folder,
    /// A file, or a link to one.
    File,
    /// Anything else: a link to a folder, a dangling link, a device.
    Other,
}

impl Entry {
    /// `entry` as the walk tells it; an error when its kind can't be told.
    fn read(entry: std::fs::DirEntry) -> std::io::Result<Entry> {
        let (kind, path) = (entry.file_type()?, entry.path());
        let kind = if kind.is_dir() {
            Kind::Folder
        } else if kind.is_file() || kind.is_symlink() && std::fs::metadata(&path).is_ok_and(|m| m.is_file()) {
            Kind::File
        } else {
            Kind::Other
        };
        Ok(Entry { name: entry.file_name(), path, kind })
    }
}

/// The sounds among `folder`'s `entries` into `found`, once every entry
/// is read: a folder whose read fails partway lists nothing, said once.
fn take(
    folder: &Path,
    entries: impl Iterator<Item = std::io::Result<Entry>>,
    depth: usize,
    extensions: &[&str],
    found: &mut Found,
) {
    let entries: Vec<Entry> = match entries.collect() {
        Ok(entries) => entries,
        Err(e) => return found.problems.push(format!("couldn't read all of {}: {e}", folder.display())),
    };
    for entry in entries {
        match entry.kind {
            Kind::Folder if depth > 0 => walk(&entry.path, depth - 1, extensions, found),
            Kind::File if depth == 0 => found.names.extend(sound_name(&entry.name, extensions)),
            _ => {}
        }
    }
}

/// The sound a file called `file_name` is: its stem, when its extension
/// is one of `extensions` and the stem a name the settings accept.
fn sound_name(file_name: &OsStr, extensions: &[&str]) -> Option<String> {
    let file = Path::new(file_name);
    let extension = file.extension()?.to_str()?;
    if !extensions.iter().any(|known| known.eq_ignore_ascii_case(extension)) {
        return None;
    }
    let stem = file.file_stem()?.to_str()?;
    is_sound(stem).then(|| stem.to_string())
}

#[cfg(test)]
mod tests;
