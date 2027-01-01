//! The saved state's files on the disk: read once at a launch, then written
//! in order, `window-state.json` before its copy in `layout.json`, each
//! whole or not at all and private, never over a file this version can't
//! read, carrying forward what a later release wrote that this one doesn't
//! understand.

use super::carry::carried;
use super::launch::{Found, Launch, Replaced, Writes, launch};
use super::read::NotUsable;
use super::stamp::{CopyMark, new_save, sha256_of, text_of};
use super::{Saved, aside, words};
use crate::language::{Said, Theirs};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The state.
pub const STATE_FILE: &str = "window-state.json";
/// Its copy for older versions, which know no other file.
pub const COPY_FILE: &str = "layout.json";

/// Where the state is saved.
#[derive(Debug)]
pub struct Store {
    folder: PathBuf,
    writes: Writes,
    /// The state last read or written, with each window of this run that
    /// has been left out of a save since: written again, it has its own back.
    last: Option<Saved>,
    /// The copies `window-state.json` is to say it knows of.
    copies: Vec<CopyMark>,
    /// What a guess replaced, until it is set aside.
    replaced: Option<Replaced>,
}

/// The state as a launch found it.
#[derive(Debug)]
pub struct Opened {
    /// Where it is saved from now on.
    pub store: Store,
    /// What was saved, if this version can read any of it.
    pub saved: Option<Saved>,
    /// What there is to say of the files.
    pub said: Vec<Said>,
}

/// What [`Store::save`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saving {
    /// Written.
    Written {
        /// A note for the log for each thing a later release kept there that
        /// this write replaced.
        replaced: Vec<String>,
        /// Why an older version would show the windows as they were, while
        /// its copy can't be written.
        copy_behind: Option<Said>,
    },
    /// Not written: the state is in a file this version can't read.
    LeftAlone,
}

impl Store {
    /// Open the state kept in `folder`. Only while it is this app's
    /// ([`super::StateLock`]).
    pub fn open(folder: &Path) -> Opened {
        let copy = folder.join(COPY_FILE);
        let Launch { saved, writes, mut copies, replaced, left_out, notice } =
            launch(&found(&folder.join(STATE_FILE)), &found(&copy));
        for mark in copies.iter_mut().filter(|mark| mark.at.is_none()) {
            mark.at = written_at(&copy);
        }
        let mut said: Vec<Said> = notice.map(|n| words::of_notice(n, folder, now())).into_iter().collect();
        if let Some(replaced) = &replaced {
            said.extend(words::left_out(left_out, &aside::place(folder, replaced)));
        }
        let store = Store { folder: folder.to_path_buf(), writes, last: saved.clone(), copies, replaced };
        Opened { store, saved, said }
    }

    /// Save `saved`, with what the state last read or written holds that
    /// this release doesn't understand. The error says why nothing was, for
    /// the person to read.
    pub fn save(&mut self, saved: Saved) -> Result<Saving, Said> {
        if self.writes == Writes::Nothing {
            return Ok(Saving::LeftAlone);
        }
        self.set_aside()?;
        let (saved, replaced) = match &self.last {
            Some(last) => carried(saved, last),
            None => (saved, Vec::new()),
        };
        let path = self.folder.join(STATE_FILE);
        let copy = self.write_state(&path, &saved).map_err(|e| words::not_saved(&path, &e))?;
        self.last = Some(with_windows_left_out(saved, self.last.take()));
        let copy_behind = match self.writes {
            Writes::Both => self.write_copy(copy),
            Writes::StateOnly | Writes::Nothing => None,
        };
        Ok(Saving::Written { replaced, copy_behind })
    }

    /// Set aside what a guess replaced, the first time: until that is done,
    /// `window-state.json` holds it alone.
    fn set_aside(&mut self) -> Result<(), Said> {
        if let Some(replaced) = &self.replaced {
            aside::set_aside(&self.folder, replaced)
                .map_err(|e| words::not_saved(&aside::place(&self.folder, replaced), &e))?;
            self.replaced = None;
        }
        Ok(())
    }

    /// Write `window-state.json`, which knows the copy on the disk and the
    /// one about to be written, so that a crash between the two is told from
    /// an older version's change. The copy to write, with its mark.
    fn write_state(&self, path: &Path, saved: &Saved) -> std::io::Result<(String, CopyMark)> {
        let save = new_save()?;
        let copy = text_of(&save, &[], &for_older_versions(saved))?;
        let mark = CopyMark { save: Some(save.clone()), sha256: sha256_of(&copy), at: Some(now()) };
        let mut copies = self.copies.clone();
        if self.writes == Writes::Both {
            copies.push(mark.clone());
        }
        write(path, &text_of(&save, &copies, saved)?)?;
        Ok((copy, mark))
    }

    /// Write `layout.json`: why it is behind, if it couldn't be.
    fn write_copy(&mut self, (text, mark): (String, CopyMark)) -> Option<Said> {
        let path = self.folder.join(COPY_FILE);
        match write(&path, &text) {
            Ok(()) => {
                self.copies = vec![mark];
                None
            }
            Err(e) => {
                eprintln!("yori-app: writing {}: {e}", path.display());
                Some(words::copy_behind(self.copies.first().and_then(|known| known.at), now()))
            }
        }
    }
}

/// `saved` without what an older version would keep and couldn't act on: it
/// can't finish a close, so it is to show the pane.
fn for_older_versions(saved: &Saved) -> Saved {
    Saved { closing: Vec::new(), ..saved.clone() }
}

/// `saved`, behind its windows those only `last` has.
fn with_windows_left_out(mut saved: Saved, last: Option<Saved>) -> Saved {
    let mut windows = last.map(|last| last.windows).unwrap_or_default();
    windows.retain(|old| saved.windows.iter().all(|w| w.id != old.id));
    windows.append(&mut saved.windows);
    saved.windows = windows;
    saved
}

fn found(path: &Path) -> Found {
    match std::fs::read_to_string(path) {
        Ok(text) => Found::Text(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Found::Nothing,
        Err(e) => Found::Unreadable(NotUsable::NotRead(Theirs::error(e))),
    }
}

/// When the file at `path` was last written, where the system says.
fn written_at(path: &Path) -> Option<u64> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().map(since_1970)
}

fn now() -> u64 {
    since_1970(SystemTime::now())
}

fn since_1970(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

/// Write `text` to `path` atomically (a new file renamed over the old),
/// private to this user.
pub(super) fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("json.new");
    {
        let mut file = open_private(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    // On the disk before anything written after it: a crash of the system
    // must not leave a copy of a state that isn't there. It is saved all the
    // same where the file system can't do that.
    #[cfg(unix)]
    if let Some(folder) = path.parent()
        && let Err(e) = std::fs::File::open(folder).and_then(|folder| folder.sync_all())
    {
        eprintln!("yori-app: syncing {}: {e}", folder.display());
    }
    Ok(())
}

fn open_private(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)
}

#[cfg(test)]
mod tests;
