//! The saved state, `window-state.json` and its copy for older versions,
//! `layout.json` ([`store`], [`mod@launch`]): what this device
//! keeps of the window across quitting and reopening: the window and its
//! sidebar, which sessions' groups the strip shows and their order,
//! the selected tab and each tab's focused pane, and this device's own
//! tabs and splits of each **solo** session,
//! never sent, with a copy of each shared session's kept for when it goes
//! solo. A shared session's tabs and splits are its structure, kept by its
//! machine. Format 3 keeps every window,
//! back to front: its size, place, sidebar, tabs and the tab it shows; a
//! format 2 file is read as one window. Written atomically (a new file
//! renamed over the old), with a format version.
//!
//! A part 1 file (format 1) also kept every tab and its splits, with the
//! terminals they showed. It is still read: its tabs are moved into their
//! sessions' structures once (`workspace/tabs.rs`), and the file is
//! written again in this format.
//!
//! What a later release of format 3 writes is kept: every struct keeps the
//! keys it doesn't know ([`OtherKeys`]), every word that names a choice the
//! value it can't read ([`OrUnknown`]), and a tab it can't show whole, in
//! its place; each write carries them forward ([`carry`]). A file whose
//! `required` features this release lacks is left alone.

use super::agents_view::Order;
use super::cache::tab::CTab;
use super::changes::DiffLayout;
use serde::{Deserialize, Serialize};
use yori_proto::keeping::{OrUnknown, OtherKeys};

mod aside;
mod block_views;
mod carry;
mod closing;
pub use block_views::{SavedPanes, SavedTerminal, SavedTurn};
mod launch;
mod lock;
#[cfg(test)]
mod made;
mod merge;
mod read;
mod saver;
mod stamp;
mod store;
mod windows;
mod words;

pub use closing::SavedClose;
pub use lock::{LOCK_FILE, StateLock};
pub use saver::Saver;
pub use store::{COPY_FILE, Opened, STATE_FILE, Saving, Store};

/// The format this app writes: 3 keeps every window.
pub const VERSION: u32 = 3;
/// The format before several windows, still read: as one window.
pub const ONE_WINDOW: u32 = 2;
/// Part 1's format, read to move its tabs into the structures.
pub const PART_1: u32 = 1;

/// The features of the saved state this release knows: a file requiring
/// any other is left alone. None yet: a change that a release of format 3
/// must not ignore comes with one.
pub const KNOWS: &[&str] = &[];

/// The whole file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    /// The format version: a file of another is ignored (a fresh layout).
    pub version: u32,
    /// The features a reader must know to read it: none that this release
    /// writes.
    #[serde(default)]
    pub required: Vec<String>,
    /// The window.
    pub window: SavedWindow,
    /// The strip's groups in this device's order.
    #[serde(default)]
    pub groups: Vec<SavedPlace>,
    /// Groups a Viewer closed here, hidden from this strip only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<SavedPlace>,
    /// The tab shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<SavedTabRef>,
    /// Each tab's focused pane.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub focus: Vec<SavedFocus>,
    /// Part 1's tabs (format 1 only), in strip order: moved into their
    /// sessions' structures at the first launch with structure.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<SavedTab>,
    /// Part 1's shown tab, an index into `tabs` (format 1 only).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub active: usize,
    /// Files: this device's own.
    #[serde(default, skip_serializing_if = "SavedFiles::is_empty")]
    pub files: SavedFiles,
    /// This device's own tabs and splits of each solo session, and its copy
    /// of each shared session's. A file of format 2 from
    /// before two homes has none: each solo session it showed is shown side
    /// by side, nothing copied from its machine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layouts: Vec<SavedLayout>,
    /// Every window, back to front (format 3): its size,
    /// place, sidebar, tabs and the tab it shows. `window` keeps the
    /// app-wide parts, and the front window's size and sidebar as format
    /// 2 has them. None: one window, as format 2 is read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<SavedAppWindow>,
    /// Device-local embedded Browser panes (`required: []`, ignored by older releases).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub browsers: Vec<super::browser::state::SavedBrowser>,
    /// The closes asked for and not done yet, for the next launch to finish:
    /// in `window-state.json` alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closing: Vec<SavedClose>,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

/// One of the app's windows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedAppWindow {
    /// Its id, `w1`…
    pub id: String,
    /// Logical width.
    pub width: f32,
    /// Logical height.
    pub height: f32,
    /// Its place on screen, where the platform says (not on Wayland).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    /// See `x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i32>,
    /// Whether it was full screen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub full_screen: bool,
    /// Its sidebar's width.
    pub sidebar_width: f32,
    /// Whether its sidebar shows in full (else the rail).
    pub sidebar_visible: bool,
    /// The layout picked for it, where that isn't Yori's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// The terminals its blocks show, private to this window.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub block_terminals: Vec<SavedTerminal>,
    /// Tab choices by layout and node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub block_tabs: Vec<SavedPanes>,
    /// Stack choices by layout and node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack_turns: Vec<SavedTurn>,
    /// The sessions' tabs it holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<SavedTabRef>,
    /// The tab it shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<SavedTabRef>,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

/// One session's tabs and splits as this device keeps them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedLayout {
    /// The machine's key.
    pub machine: String,
    /// The session's id there.
    pub session: String,
    /// Its tabs, in order, as the launch cache writes a structure's: one
    /// this release can't show (a later release's) is kept as it was.
    pub tabs: Vec<OrUnknown<CTab>>,
    /// The terminals this device has placed or seen listed in it, by id: one
    /// listed that isn't is new here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known: Vec<String>,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

/// What this device keeps of files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedFiles {
    /// Machines whose folders are shown (hidden by default, every machine
    /// alike), by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<String>,
    /// Machines whose trees show hidden entries, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    /// Groups of pins collapsed in the sidebar.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collapsed: Vec<SavedGroup>,
    /// The viewer tabs, in the order they were opened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub viewers: Vec<SavedViewer>,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

impl SavedFiles {
    fn is_empty(&self) -> bool {
        self.folders.is_empty()
            && self.hidden.is_empty()
            && self.collapsed.is_empty()
            && self.viewers.is_empty()
            && self.other == OtherKeys::default()
    }
}

/// A group of pins, by its machine and id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedGroup {
    /// The machine's key.
    pub machine: String,
    /// The group's id there.
    pub group: String,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

/// A viewer tab: its file, and the session whose group it sits in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedViewer {
    /// The machine's key.
    pub machine: String,
    /// The file, from that machine's home or absolute.
    pub path: String,
    /// The session's id there, if it sits in its group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The window it was in (format 3), else the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<String>,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// The window's size, place and sidebar.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedWindow {
    /// Logical width.
    pub width: f32,
    /// Logical height.
    pub height: f32,
    /// Its position on screen, where the platform says (not on Wayland).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    /// See `x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i32>,
    /// The sidebar's width.
    pub sidebar_width: f32,
    /// Whether the sidebar shows in full (else it is the rail).
    pub sidebar_visible: bool,
    /// The starred machine's id (its fingerprint), unless it is this one
    /// (this device's own).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub star: Option<String>,
    /// The order machine rows were dragged into, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub machine_order: Vec<String>,
    /// The machines collapsed in the sidebar, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collapsed: Vec<String>,
    /// Every other machine this device has listed, by id: only one not
    /// among them is new here (machines past the 32nd start collapsed).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known_machines: Vec<String>,
    /// How many times each catalog agent was started on each machine from
    /// this device, by machine id and catalog id: the pins' most-used agent.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub agent_starts: std::collections::BTreeMap<String, std::collections::BTreeMap<String, u32>>,
    /// How the changes view lays out a diff, `side-by-side` or `unified`
    /// (the default, never written): remembered on this device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_layout: Option<OrUnknown<DiffLayout>>,
    /// How the Agents view orders its rows, `machine` or `urgency` (the
    /// default, never written): this device's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agents_order: Option<OrUnknown<Order>>,
    /// The Agents view shows only agents your person started.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub agents_mine_only: bool,
    /// Whether the first-launch quick start guide is still pending on this
    /// device (true only on a fresh install until dismissed or completed).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quick_start_pending: bool,
    /// Whether this device has already asked the user to pick a preferred
    /// agent for pin quick actions.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub preferred_agent_asked: bool,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

impl SavedWindow {
    /// The changes view's layout it kept (unified when none, or one this
    /// release doesn't know).
    pub fn diff_layout(&self) -> DiffLayout {
        self.diff_layout.as_ref().and_then(OrUnknown::known).copied().unwrap_or_default()
    }

    /// The Agents view's order it kept (by urgency when none, or one this
    /// release doesn't know).
    pub fn agents_order(&self) -> Order {
        self.agents_order.as_ref().and_then(OrUnknown::known).copied().unwrap_or_default()
    }
}

/// A session, on its machine (`machine` its key, `session` its id).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedPlace {
    /// The machine's key.
    pub machine: String,
    /// The session's id there.
    pub session: String,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

/// A tab of a session's structure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTabRef {
    /// The machine's key.
    pub machine: String,
    /// The session's id there.
    pub session: String,
    /// The tab's id in its structure.
    pub tab: String,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

/// A tab's focused pane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedFocus {
    /// The machine's key.
    pub machine: String,
    /// The session's id there.
    pub session: String,
    /// The tab's id in its structure.
    pub tab: String,
    /// The pane's id in it.
    pub pane: String,
    /// The keys a later release added, written back as they were.
    #[serde(flatten)]
    pub other: OtherKeys,
}

/// One of part 1's tabs (format 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedTab {
    /// Its panes.
    pub root: SavedNode,
    /// The index, in tree order, of the pane with focus.
    pub focus: usize,
}

/// One of part 1's tabs' panes, as in `layout::Node` (format 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedNode {
    /// One pane, and the terminal it shows (none if it never had one).
    Pane {
        /// The terminal's id, as the client crate gives it.
        terminal: Option<String>,
    },
    /// A split.
    Split {
        /// `right` or `down`.
        axis: String,
        /// The first part's share.
        ratio: f32,
        /// Left or top.
        first: Box<SavedNode>,
        /// Right or bottom.
        second: Box<SavedNode>,
    },
}

#[cfg(test)]
mod tests;
