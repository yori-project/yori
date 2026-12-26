//! Reading `layout.json` and writing it again, atomically and private,
//! never over a file this version couldn't read, and carrying forward
//! what a later release wrote that this one doesn't understand.

use super::carry::carried;
use super::{KNOWS, ONE_WINDOW, PART_1, Saved, VERSION};
use crate::language::messages::config;
use crate::language::{Message, Said, Theirs};
use crate::model::cache::tab::tab_in;
use std::io::Write as _;
use std::path::Path;
use yori_proto::keeping::{NotRead, OrUnknown, read_json};

/// What was found at `layout.json`'s place.
#[derive(Debug, Clone, PartialEq)]
// Read once at launch, and moved out at once: its size doesn't matter.
#[allow(clippy::large_enum_variant)]
pub enum Loaded {
    /// Nothing: the first launch.
    Nothing,
    /// A layout this version reads (format 1's tabs in `tabs`).
    Saved(Saved),
    /// A file this version can't read (a newer format, features it lacks,
    /// or damaged), and why. It is left as it is and never written over
    /// (state is never silently reset).
    Kept(Message),
}

/// Read `path`.
pub fn load(path: &Path) -> Loaded {
    match std::fs::read_to_string(path) {
        Ok(text) => read(path, &text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded::Nothing,
        Err(e) => Loaded::Kept(config::layout_not_read(shown(path), Theirs::error(e))),
    }
}

/// The layout in `text`, which `path` holds.
fn read(path: &Path, text: &str) -> Loaded {
    let malformed = |why: Said| Loaded::Kept(config::layout_malformed(shown(path), why));
    let newer = |needs: Said| Loaded::Kept(config::layout_newer(shown(path), needs));
    let value: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return malformed(Theirs::error(e).into()),
    };
    match value.get("version").and_then(|v| v.as_u64()) {
        Some(v) if [VERSION, ONE_WINDOW, PART_1].map(u64::from).contains(&v) => {}
        Some(v) if v > u64::from(VERSION) => return newer(config::version(Theirs::number(v)).into()),
        _ => return malformed(config::version_unknown().into()),
    }
    match read_json::<Saved>(text, KNOWS) {
        Ok(saved) => Loaded::Saved(understood(without_others_tabs(saved), &value)),
        Err(NotRead::NeedsFeatures(needs)) => newer(Theirs::code(needs.lacking.join(", ")).into()),
        Err(NotRead::Malformed(e)) => malformed(Theirs::error(e).into()),
    }
}

fn shown(path: &Path) -> Theirs {
    Theirs::path(path.display().to_string())
}

/// `saved` with part 1's tabs only from a format 1 file: only format 1
/// kept tabs; format 2's would be another build's mistake.
fn without_others_tabs(mut saved: Saved) -> Saved {
    if saved.version != PART_1 {
        saved.tabs.clear();
        saved.active = 0;
    }
    saved
}

/// `saved`, read from the file `value`, with every tab of a session's
/// layout that this release can't turn into one of its own (an id or a
/// ratio it doesn't read) kept as the file has it, unshown, like one whose
/// kind it doesn't know.
fn understood(mut saved: Saved, value: &serde_json::Value) -> Saved {
    for (l, layout) in saved.layouts.iter_mut().enumerate() {
        for (t, tab) in layout.tabs.iter_mut().enumerate() {
            if let OrUnknown::Known(known) = tab
                && tab_in(known).is_none()
            {
                *tab = OrUnknown::Unknown(value["layouts"][l]["tabs"][t].clone());
            }
        }
    }
    saved
}

/// Where the layout is saved: refuses to write over a file it couldn't
/// read, and carries forward what the file it last read or wrote holds
/// that this release doesn't understand.
#[derive(Debug, Clone)]
pub struct Store {
    path: std::path::PathBuf,
    kept: Option<Said>,
    last: Option<Saved>,
}

impl Store {
    /// Open `path`: the store, and the layout it holds if this version reads it.
    pub fn open(path: &Path) -> (Store, Option<Saved>) {
        let (saved, kept) = match load(path) {
            Loaded::Nothing => (None, None),
            Loaded::Saved(saved) => (Some(saved), None),
            Loaded::Kept(why) => (None, Some(why.into())),
        };
        (Store { path: path.to_path_buf(), kept, last: saved.clone() }, saved)
    }

    /// Why nothing is saved, when the file there couldn't be read.
    pub fn problem(&self) -> Option<&Said> {
        self.kept.as_ref()
    }

    /// Save `saved`, with what the layout last read or written holds that
    /// this release doesn't understand, unless the file there is one this
    /// version couldn't read.
    pub fn save(&mut self, saved: Saved) -> std::io::Result<Saving> {
        if self.kept.is_some() {
            return Ok(Saving::LeftAlone);
        }
        let (saved, replaced) = match &self.last {
            Some(last) => carried(saved, last),
            None => (saved, Vec::new()),
        };
        write(&self.path, &saved)?;
        self.last = Some(saved);
        Ok(Saving::Written { replaced })
    }
}

/// What [`Store::save`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saving {
    /// Written, with a note for each thing a later release kept there that
    /// this write replaced.
    Written {
        /// The notes, for the log.
        replaced: Vec<String>,
    },
    /// Not written: the file there is one this version couldn't read.
    LeftAlone,
}

/// Write `saved` to `path` atomically, private to this user.
pub fn write(path: &Path, saved: &Saved) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(saved).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.new");
    {
        let mut file = open_private(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    std::fs::rename(&tmp, path)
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
