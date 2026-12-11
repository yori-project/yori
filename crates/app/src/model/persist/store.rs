//! Reading `layout.json` and writing it again, atomically and private,
//! never over a file this version couldn't read, and carrying forward
//! what a later release wrote that this one doesn't understand.

use super::carry::carried;
use super::{KNOWS, ONE_WINDOW, PART_1, Saved, VERSION};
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
    Kept(String),
}

/// Read `path`.
pub fn load(path: &Path) -> Loaded {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Loaded::Nothing,
        Err(e) => return Loaded::Kept(format!("{} can't be read ({e})", path.display())),
    };
    let keep = |why: String| {
        Loaded::Kept(format!(
            "{} {why}: it's left as it is, and this window's layout isn't saved over it",
            path.display()
        ))
    };
    let value: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return keep(format!("isn't a layout this Yori can read ({e})")),
    };
    if let Some(why) = unread_version(&value) {
        return keep(why);
    }
    match read_json::<Saved>(&text, KNOWS) {
        Ok(saved) => Loaded::Saved(understood(without_others_tabs(saved), &value)),
        Err(NotRead::NeedsFeatures(needs)) => {
            keep(format!("is from a newer Yori and needs features this one lacks ({})", needs.lacking.join(", ")))
        }
        Err(NotRead::Malformed(e)) => keep(format!("isn't a layout this Yori can read ({e})")),
    }
}

/// Why this version doesn't read a layout of `value`'s format, if it doesn't.
fn unread_version(value: &serde_json::Value) -> Option<String> {
    match value.get("version").and_then(|v| v.as_u64()) {
        Some(v) if v == u64::from(VERSION) || v == u64::from(ONE_WINDOW) || v == u64::from(PART_1) => None,
        Some(v) if v > u64::from(VERSION) => {
            Some(format!("is from a newer Yori (format {v}; this one reads {VERSION})"))
        }
        other => Some(format!("is in a format this Yori doesn't read ({other:?})")),
    }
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
    kept: Option<String>,
    last: Option<Saved>,
}

impl Store {
    /// Open `path`: the store, and the layout it holds if this version reads it.
    pub fn open(path: &Path) -> (Store, Option<Saved>) {
        let (saved, kept) = match load(path) {
            Loaded::Nothing => (None, None),
            Loaded::Saved(saved) => (Some(saved), None),
            Loaded::Kept(why) => (None, Some(why)),
        };
        (Store { path: path.to_path_buf(), kept, last: saved.clone() }, saved)
    }

    /// Why nothing is saved, when the file there couldn't be read.
    pub fn problem(&self) -> Option<&str> {
        self.kept.as_deref()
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
