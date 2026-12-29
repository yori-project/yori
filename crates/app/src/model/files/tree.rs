//! One machine's folder tree: where its home is, which folders are
//! expanded in which place (the machine's own tree from home, or a pin's
//! from its folder) and which pins are open, each folder's listing, once
//! per folder however many places draw it, and the listings waiting
//! their turn.
//!
//! A folder is kept by its **key**: its path as reached, written from
//! home when it is home or under it (`""`, `code/ci`), else absolute
//! (`/srv/ci`). The machine's tree draws paths from home and a pin's tree
//! absolute paths, and both find one folder's listing by its key.

use super::{IN_FLIGHT, MAX_EXPANDED, QUEUED, sort};
use crate::language::Said;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use yori_client::PinId;
use yori_client::files::Listing;

/// Why a folder couldn't be listed, with the words to show. Whether the
/// path isn't there is its daemon's reason, never read from the words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Its daemon said the path isn't there.
    NotThere(Said),
    /// Anything else: another refusal, an older daemon's words, or the
    /// machine not answering.
    Other(Said),
}

impl Refusal {
    /// What to show.
    pub fn words(&self) -> &Said {
        match self {
            Refusal::NotThere(words) | Refusal::Other(words) => words,
        }
    }
}

/// A folder's listing as the tree has it.
#[derive(Debug, Clone, PartialEq)]
pub enum Listed {
    /// Asked for, not answered yet (nothing listed before).
    Reading,
    /// Its entries, as shown: folders first, then files, each by name.
    Done(Listing),
    /// It couldn't be listed, and why.
    Failed(Refusal),
}

/// Where a tree starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Top {
    /// The machine's home: its folder tree, under the folders button.
    Home,
    /// A pin's folder, under the pin's row.
    Pin(PinId),
}

/// One of a machine's at most [`MAX_EXPANDED`] expansions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expansion {
    /// A pin is open, showing its folder's files.
    Pin {
        /// The pin.
        pin: PinId,
        /// Its folder, absolute.
        folder: String,
    },
    /// A folder is expanded in the tree from `top`.
    Folder {
        /// Which tree.
        top: Top,
        /// Its path as that tree draws it: from home, or absolute in a
        /// pin's.
        path: String,
    },
}

/// Why a listing was asked for, for which one waits and which one goes
/// when too many wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// A place draws it: an opening, an expansion, a read again.
    Drawn,
    /// Only to see whether a pin's folder is there.
    Check,
}

/// One machine's tree.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    /// The machine's folder tree is shown (its folders button).
    pub open: bool,
    /// Hidden entries (names starting with `.`) are shown.
    pub hidden: bool,
    /// The machine's home, as its daemon resolved it (from listing it).
    pub home: Option<PathBuf>,
    /// The open pins and expanded folders, oldest first.
    pub expanded: Vec<Expansion>,
    /// Current folder in the machine's browser (`None` uses the machine's
    /// configured default folder, or `~`).
    pub browsing: Option<String>,
    /// Current folder for each open pin in Browse mode (absent uses the pin's
    /// own folder).
    pub pin_browsing: BTreeMap<PinId, String>,
    /// Each folder's listing, by its key.
    pub listings: HashMap<String, Listed>,
    /// Folders showing every row past the cap ("N more" clicked), by key.
    pub all_rows: BTreeSet<String>,
    /// Listings in flight.
    pub(super) in_flight: usize,
    /// Listings waiting, by key, oldest first.
    pub(super) queue: VecDeque<(String, Purpose)>,
}

impl Tree {
    /// The key of `path` (from home, or absolute): from home when it is
    /// home or under it, by its components, else as it is.
    pub fn key(&self, path: &str) -> String {
        let Some(home) = &self.home else { return path.to_string() };
        match Path::new(path).strip_prefix(home) {
            Ok(rest) => rest.display().to_string(),
            Err(_) => path.to_string(),
        }
    }

    /// The listing of the folder at `path` (from home, or absolute).
    pub fn listing(&self, path: &str) -> Option<&Listed> {
        self.listings.get(&self.key(path))
    }

    /// Whether `folder` is drawn expanded in the tree from `top`: home
    /// itself while the folder tree is shown.
    pub fn is_expanded(&self, top: Top, folder: &str) -> bool {
        if top == Top::Home && folder.is_empty() {
            return self.open;
        }
        (top != Top::Home || self.open) && self.has_folder(top, folder)
    }

    /// Whether `folder` of the tree from `top` is among the expansions,
    /// drawn or not (the home tree's are kept while it is hidden).
    pub(super) fn has_folder(&self, top: Top, folder: &str) -> bool {
        self.expanded.iter().any(|e| matches!(e, Expansion::Folder { top: t, path } if *t == top && path == folder))
    }

    /// Whether `pin` is open.
    pub fn is_open(&self, pin: PinId) -> bool {
        self.expanded.iter().any(|e| matches!(e, Expansion::Pin { pin: p, .. } if *p == pin))
    }

    /// The open pins, each with its folder, oldest first.
    pub fn open_pins(&self) -> impl Iterator<Item = (PinId, &str)> {
        self.expanded.iter().filter_map(|e| match e {
            Expansion::Pin { pin, folder } => Some((*pin, folder.as_str())),
            Expansion::Folder { .. } => None,
        })
    }

    /// Add `e`, the newest; past [`MAX_EXPANDED`] the oldest goes, a pin
    /// with every folder of its tree, but never the pin whose tree `e` is
    /// in (its folder would go with it).
    pub(super) fn expand(&mut self, e: Expansion) {
        let own_pin = match e {
            Expansion::Folder { top: Top::Pin(pin), .. } => Some(pin),
            _ => None,
        };
        self.expanded.push(e);
        if self.expanded.len() <= MAX_EXPANDED {
            return;
        }
        let is_own_pin = |x: &Expansion| matches!(x, Expansion::Pin { pin, .. } if Some(*pin) == own_pin);
        let oldest = self.expanded.iter().position(|x| !is_own_pin(x)).expect("past the bound, more than its own pin");
        if let Expansion::Pin { pin, .. } = self.expanded.remove(oldest) {
            self.close_pin(pin);
        }
    }

    /// Collapse `folder` of the tree from `top`, with every folder of that
    /// tree under it.
    pub(super) fn collapse(&mut self, top: Top, folder: &str) {
        self.expanded.retain(|e| match e {
            Expansion::Folder { top: t, path } => *t != top || !Path::new(path).starts_with(folder),
            Expansion::Pin { .. } => true,
        });
    }

    /// Close `pin`, and forget every folder expanded in its tree.
    pub fn close_pin(&mut self, pin: PinId) {
        self.pin_browsing.remove(&pin);
        self.expanded.retain(|e| match e {
            Expansion::Pin { pin: p, .. } => *p != pin,
            Expansion::Folder { top, .. } => *top != Top::Pin(pin),
        });
    }

    /// The listing of the folder keyed `key` came, or why not. A refusal
    /// keeps what was listed before (a machine away keeps its rows) unless
    /// its daemon said the folder isn't there: then every folder expanded
    /// at or under it, in any tree, collapses (an open pin stays open,
    /// saying why).
    pub(super) fn take_listing(&mut self, key: &str, result: Result<Listing, Refusal>) {
        match result {
            Ok(mut listing) => {
                if key.is_empty() {
                    self.learn_home(listing.folder.clone());
                }
                sort(&mut listing.entries);
                self.listings.insert(key.to_string(), Listed::Done(listing));
            }
            Err(refusal @ Refusal::NotThere(_)) => {
                self.listings.insert(key.to_string(), Listed::Failed(refusal));
                if !key.is_empty() {
                    self.collapse_gone(key);
                }
            }
            Err(refusal) => {
                if !matches!(self.listings.get(key), Some(Listed::Done(_))) {
                    self.listings.insert(key.to_string(), Listed::Failed(refusal));
                }
            }
        }
    }

    /// Every folder expanded at or under the folder keyed `gone`, in any
    /// tree, collapses.
    pub(super) fn collapse_gone(&mut self, gone: &str) {
        let expanded = std::mem::take(&mut self.expanded);
        self.expanded = expanded
            .into_iter()
            .filter(|e| match e {
                Expansion::Folder { path, .. } => !Path::new(&self.key(path)).starts_with(gone),
                Expansion::Pin { .. } => true,
            })
            .collect();
    }

    /// Home is where its listing says. Every key absolute and under it is
    /// written again from home: a listing done beats one reading or
    /// refused, and of two of a kind the one from home stays; "N more" is
    /// a union; one waiting listing for each key, drawn if either was.
    fn learn_home(&mut self, home: PathBuf) {
        if self.home.as_ref() == Some(&home) {
            return;
        }
        self.home = Some(home);
        let moved: Vec<(String, String)> =
            self.listings.keys().map(|k| (k.clone(), self.key(k))).filter(|(old, new)| old != new).collect();
        for (old, new) in moved {
            let Some(listed) = self.listings.remove(&old) else { continue };
            let done = |l: &Listed| matches!(l, Listed::Done(_));
            if !self.listings.get(&new).is_some_and(|kept| done(kept) || !done(&listed)) {
                self.listings.insert(new, listed);
            }
        }
        self.all_rows = std::mem::take(&mut self.all_rows).iter().map(|k| self.key(k)).collect();
        let mut queue: VecDeque<(String, Purpose)> = VecDeque::new();
        for (k, purpose) in std::mem::take(&mut self.queue) {
            let k = self.key(&k);
            match queue.iter_mut().find(|(q, _)| *q == k) {
                Some(waiting) if purpose == Purpose::Drawn => waiting.1 = Purpose::Drawn,
                Some(_) => {}
                None => queue.push_back((k, purpose)),
            }
        }
        self.queue = queue;
    }

    /// Ask for the listing of the folder keyed `key`, for `purpose`: now,
    /// while fewer than [`IN_FLIGHT`] are; else it waits once (a check
    /// asked again to be drawn is drawn). Past [`QUEUED`] waiting, a drawn
    /// one drops the oldest check, else the oldest drawn; a check drops the
    /// oldest check, else isn't kept. Whether to ask now.
    pub(super) fn ask(&mut self, key: &str, purpose: Purpose) -> bool {
        let fresh = !self.listings.contains_key(key);
        if fresh {
            self.listings.insert(key.to_string(), Listed::Reading);
        }
        if self.in_flight < IN_FLIGHT {
            self.in_flight += 1;
            return true;
        }
        if let Some(waiting) = self.queue.iter_mut().find(|(k, _)| k == key) {
            if purpose == Purpose::Drawn {
                waiting.1 = Purpose::Drawn;
            }
            return false;
        }
        if self.queue.len() >= QUEUED && !self.make_room_for(purpose) {
            if fresh {
                self.listings.remove(key);
            }
            return false;
        }
        self.queue.push_back((key.to_string(), purpose));
        false
    }

    /// The queue full: drop the oldest check, else for a drawn one the
    /// oldest drawn, forgetting a listing that was only waiting. Whether
    /// there is room now (a check never drops a drawn one).
    fn make_room_for(&mut self, purpose: Purpose) -> bool {
        let check = self.queue.iter().position(|(_, p)| *p == Purpose::Check);
        let dropped = match (check, purpose) {
            (Some(i), _) => self.queue.remove(i),
            (None, Purpose::Drawn) => self.queue.pop_front(),
            (None, Purpose::Check) => return false,
        };
        if let Some((gone, _)) = dropped
            && self.listings.get(&gone) == Some(&Listed::Reading)
        {
            self.listings.remove(&gone);
        }
        true
    }

    /// A listing in flight was answered: the next waiting one to ask for,
    /// if any.
    pub(super) fn answered(&mut self) -> Option<String> {
        self.in_flight = self.in_flight.saturating_sub(1);
        let (next, _) = self.queue.pop_front()?;
        self.in_flight += 1;
        Some(next)
    }

    /// The folders listed whose path crosses a symlink: each as reached
    /// (under home, or as asked) and as its daemon resolved it, for
    /// [`super::resolve`].
    pub fn aliases(&self) -> Vec<(PathBuf, PathBuf)> {
        let Some(home) = &self.home else { return Vec::new() };
        self.listings
            .iter()
            .filter_map(|(path, listed)| {
                let Listed::Done(listing) = listed else { return None };
                let reached = if path.is_empty() { home.clone() } else { home.join(path) };
                (reached != listing.folder).then(|| (reached, listing.folder.clone()))
            })
            .collect()
    }
}
