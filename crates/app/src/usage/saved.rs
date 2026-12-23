//! `usage.json`: the install's usage ID, the usage ID each machine last
//! told and the day last reported, private to this user. It is made only
//! where there is none, and what is learned later is written only over the
//! install it was learned for, so nothing brings back a file deleted
//! meanwhile.

use super::utc_day::UtcDay;
use crate::model::workspace::usage::OwnedMachine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

/// The file's format.
const FORMAT: u32 = 1;
/// The largest file read: well over what every machine's entry takes.
const MAX_BYTES: u64 = 1 << 20;
/// How long the install's usage ID is.
const ID_BYTES: usize = 16;

/// What `usage.json` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Saved {
    format: u32,
    /// The install's usage ID, as it is sent.
    install: String,
    /// The usage ID each machine last told, by the app's id for it.
    #[serde(default)]
    machines: BTreeMap<String, String>,
    /// The day last reported.
    #[serde(default)]
    reported: Option<UtcDay>,
}

impl Saved {
    /// A new install, its usage ID from the OS's random numbers.
    fn new() -> io::Result<Saved> {
        let mut id = [0; ID_BYTES];
        getrandom::fill(&mut id).map_err(io::Error::other)?;
        Ok(Saved { format: FORMAT, install: hex(&id), machines: BTreeMap::new(), reported: None })
    }

    /// The install's usage ID.
    pub fn install(&self) -> &str {
        &self.install
    }

    /// The day last reported.
    pub fn reported(&self) -> Option<UtcDay> {
        self.reported
    }

    /// The usage ID machine `key` last told.
    pub fn machine_id(&self, key: &str) -> Option<&str> {
        self.machines.get(key).map(String::as_str)
    }

    /// Take in what `machines` told. Where they are all there are
    /// (`complete`), any other is forgotten.
    pub fn learn(&mut self, machines: &[OwnedMachine], complete: bool) {
        if complete {
            self.machines.retain(|key, _| machines.iter().any(|m| m.key == *key));
        }
        for machine in machines {
            if let Some(id) = &machine.told {
                self.machines.insert(machine.key.clone(), id.to_string());
            }
        }
    }

    fn is_readable(&self) -> bool {
        self.format == FORMAT && is_id(&self.install) && self.machines.values().all(|id| is_id(id))
    }
}

/// `usage.json`, at its place.
pub(super) struct UsageFile {
    path: PathBuf,
}

impl UsageFile {
    /// The one at `path`, whether there or not.
    pub fn at(path: PathBuf) -> UsageFile {
        UsageFile { path }
    }

    /// What it holds; `None` where there is none, or none this version can
    /// read.
    pub fn read(&self) -> Option<Saved> {
        if !std::fs::symlink_metadata(&self.path).ok()?.is_file() {
            return None;
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&self.path).ok()?.take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
        serde_json::from_slice(&bytes).ok().filter(Saved::is_readable)
    }

    /// What it holds, made first with a new usage ID where there is none
    /// (in place of one that can't be read). Two copies of the app making
    /// it at once both get the one that was made.
    pub fn read_or_make(&self) -> io::Result<Saved> {
        if let Some(saved) = self.read() {
            return Ok(saved);
        }
        remove(&self.path)?;
        let temp = self.write_beside(&Saved::new()?)?;
        // A hard link fails where the name is taken; a rename would replace it.
        let made = std::fs::hard_link(&temp, &self.path);
        remove(&temp)?;
        match made {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
            _ => self.sync_folder(),
        }
        self.read().ok_or_else(|| io::Error::other("usage.json can't be read back"))
    }

    /// Write `saved` over the file, only while it is still there and the
    /// same install's.
    pub fn update(&self, saved: &Saved) -> io::Result<()> {
        if self.read().is_none_or(|there| there.install != saved.install) {
            return Err(io::Error::other("usage.json is no longer this install's"));
        }
        let temp = self.write_beside(saved)?;
        std::fs::rename(&temp, &self.path).inspect_err(|_| drop(remove(&temp)))?;
        self.sync_folder();
        Ok(())
    }

    /// Note that install `install`'s report was taken for `day`.
    pub fn note_reported(&self, install: &str, day: UtcDay) -> io::Result<()> {
        match self.read().filter(|there| there.install == install) {
            Some(there) => self.update(&Saved { reported: Some(day), ..there }),
            None => Ok(()),
        }
    }

    /// Delete it, and whatever a write that was cut short left beside it.
    pub fn delete(&self) {
        // One that stays is deleted at the next start, or the next change.
        let _ = remove(&self.path);
        let (Some(folder), Some(start)) = (self.path.parent(), self.temp_start()) else { return };
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().starts_with(&start) {
                let _ = remove(&entry.path());
            }
        }
    }

    /// `saved` in a new file of its own beside this one, private to this
    /// user and on the disk.
    fn write_beside(&self, saved: &Saved) -> io::Result<PathBuf> {
        let start = self.temp_start().ok_or(io::ErrorKind::InvalidInput)?;
        let temp = self.path.with_file_name(format!("{start}{}", std::process::id()));
        remove(&temp)?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        let text = serde_json::to_string_pretty(saved).map_err(io::Error::other)?;
        file.write_all(text.as_bytes()).and_then(|()| file.sync_all()).inspect_err(|_| drop(remove(&temp)))?;
        Ok(temp)
    }

    /// How the names of the files written beside it start.
    fn temp_start(&self) -> Option<String> {
        Some(format!(".{}.new.", self.path.file_name()?.to_str()?))
    }

    /// The folder on the disk too, where the system can.
    fn sync_folder(&self) {
        if let Some(folder) = self.path.parent().and_then(|dir| std::fs::File::open(dir).ok()) {
            let _ = folder.sync_all();
        }
    }
}

/// Remove `path`, if it is there.
fn remove(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Whether `id` is a usage ID as the collector takes one.
fn is_id(id: &str) -> bool {
    id.len() == 2 * ID_BYTES && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests;
