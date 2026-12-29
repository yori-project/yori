//! The strip's tabs, from each session's structure: every session with tabs, on
//! every machine the app shows, is a group of the strip, its tabs in the
//! structure's order; the groups are in this device's own order. What the
//! window draws is always the daemon's last structure of each session with this
//! app's edits not yet answered drawn over it ([`super::super::structure`]), so
//! an edit shows at once and one the daemon refuses is undone, its reason
//! in the pane bar.
//!
//! The window's [`Layout`] is rebuilt from that after every change
//! ([`Workspace::rebuild`]), with app-local tab and pane ids that stay
//! with the structure's ids for as long as they last; focus, the tab
//! shown, the groups' order and which groups a Viewer hid are this
//! device's own.
//!
//! **Two homes**: only a **shared** session's tabs
//! are its machine's structure, as its daemon says ([`SessionView::shared`]). A
//! solo session's are this device's own ([`Own`], kept in `window-state.json`,
//! never sent): every edit is drawn and kept here at once, as soon as the
//! terminals it names have started, never refused for a machine not
//! answering. On going solo this device keeps the shared structure it had
//! as its own (each shared session's is copied as it changes); on becoming
//! shared, an Owner's device that keeps a layout of it gives it its first
//! tabs; a terminal new to a solo session gets a tab of its own at the end
//! of its group ([`Workspace::settle_homes`]).

mod attachments;
pub(super) mod closing;
mod confirmed;
pub use confirmed::ForkRequest;
mod edits;
mod homes;
mod launch;
pub(super) use launch::Destination;
mod machine_state;
mod moving;
mod new_terminals;
mod open_session;
mod rebuild;
mod saved;
mod strip_view;

use super::*;
use crate::language::Said;
use yori_client::{Axis as SAxis, PaneId as SPaneId, TabId as STabId};

/// The most tabs open on this device.
pub const MAX_TABS: usize = 128;
/// The most terminals attached in all.
pub const MAX_ATTACHED: usize = 512;
/// The most places the groups' order remembers.
const MAX_ORDER: usize = 1024;

/// What closing a pane does to its terminal ([`Workspace::closing`]).
pub(super) enum Closing {
    /// Nothing: it keeps running.
    Leave,
    /// Remove it from the list: it has ended, or was lost.
    Remove(TerminalId),
    /// End its program (nobody else is on it), then remove it.
    End(TerminalId),
    /// Ask first: someone else is on it.
    Ask(TerminalId),
}

/// One of this app's edits, drawn until its machine's daemon answers it.
#[derive(Debug, Clone)]
pub(super) struct Pending {
    /// Which edit, for its answer.
    pub id: u64,
    /// The session it changes. A new session's is provisional
    /// ([`Workspace::provisional`]) until its terminal has started.
    pub place: Place,
    /// The edit.
    pub op: Op,
    /// Sent, waiting for its answer.
    pub sent: bool,
    /// Its terminal couldn't be started: drawn here only, never sent,
    /// until its pane is closed.
    pub failed: bool,
    /// The end it waits for: drawn, but neither sent nor kept until that
    /// end is answered done ([`super::ending`]).
    pub held_by: Option<u64>,
}

/// A solo session's tabs and splits as this device keeps them: its own, in
/// `window-state.json`, never sent.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Own {
    /// Its tabs, in order.
    pub tabs: Vec<STab>,
    /// The terminals of its session this device has placed or seen listed:
    /// one listed that isn't is new here, and gets a tab of its own at the
    /// end of its group.
    pub known: BTreeSet<TerminalId>,
    /// Its session has been listed since this layout was made: once it no
    /// longer is, the layout goes.
    pub listed: bool,
}

/// A session's tabs in `window-state.json` that a later release added, which
/// this release keeps there without showing.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct KeptTabs {
    /// Their ids, as written.
    pub ids: Vec<String>,
    /// The terminals the layout knew, written back while this device keeps
    /// no tab of its own there.
    pub known: Vec<String>,
}

/// What the window keeps of the strip.
#[derive(Debug, Default)]
pub(super) struct Strip {
    /// This app's edits not yet answered, in the order they were made.
    pub pending: Vec<Pending>,
    /// Exact destinations confirmed by start replies, not yet listed.
    pub confirmed: BTreeSet<Place>,
    /// The last edit's number.
    pub next_op: u64,
    /// The groups in this device's order.
    pub order: Vec<Place>,
    /// Groups a Viewer closed here.
    pub hidden: BTreeSet<Place>,
    /// Each tab's session and its id there.
    pub tab_keys: HashMap<TabId, (Place, STabId)>,
    /// The other way.
    pub tab_ids: HashMap<(Place, STabId), TabId>,
    /// Each pane's session and its id there.
    pub pane_keys: HashMap<PaneId, (Place, SPaneId)>,
    /// The other way.
    pub pane_ids: HashMap<(Place, SPaneId), PaneId>,
    /// Focus kept from `window-state.json`, for tabs not drawn yet.
    pub focus: HashMap<(Place, STabId), SPaneId>,
    /// The tab to show once it's drawn (from `window-state.json`).
    pub selected: Option<(Place, STabId)>,
    /// The settings tab's id, while it's open.
    pub settings: Option<TabId>,
    /// The last provisional session's number.
    pub provisional: u64,
    /// Tabs past [`MAX_TABS`], not drawn.
    pub unshown: usize,
    /// Sessions with no structure a Viewer opened here: its terminals side
    /// by side, read-only, this strip's alone, since a Viewer can't give a
    /// session its first tab. An Editor's too, of a shared
    /// session no Owner's device has given its first tabs yet.
    pub viewing: BTreeSet<Place>,
    /// This device's own tabs of each solo session it shows, and a copy of each
    /// shared session's structure, kept for when it goes solo.
    pub own: HashMap<Place, Own>,
    /// Shared sessions with no tabs this device has offered its own to: once
    /// each time it is shared.
    pub offered: BTreeSet<Place>,
    /// The window each tab not drawn yet goes to: one
    /// made here, the window it was asked from; one from `window-state.json`, the
    /// window it was in.
    pub windows: HashMap<(Place, STabId), super::super::layout::WindowId>,
    /// The tab each window other than the current showed, from
    /// `window-state.json`, to show once it's drawn.
    pub window_selected: Vec<(super::super::layout::WindowId, Place, STabId)>,
    /// The terminals this app has asked its machine to move to a private
    /// session, until each is there or refused.
    pub going_private: Vec<super::private::GoingPrivate>,
    /// Sessions whose layout in `window-state.json` holds tabs a later release
    /// added. Its layout is written while its session lasts, with no tab
    /// of this device's own if need be, so each write carries the kept
    /// tabs on; it goes with the session, or with its machine forgotten.
    pub kept: HashMap<Place, KeptTabs>,
    /// Each window whose tab shown, in `window-state.json`, is a kept one, and
    /// the tab it showed instead once the restore was done (`None` until
    /// then): the kept one is written as its tab shown until the person
    /// shows another there.
    pub kept_selected: HashMap<super::super::layout::WindowId, Option<TabId>>,
    /// The ends sent before their panes' closes, and what waits on them.
    pub endings: super::ending::Endings,
}

/// Where [`Workspace::pane_to_tab`] puts a pane's new tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabSlot {
    /// Right after the tab it leaves (`pane.to-tab`, the bar's button).
    AfterItsTab,
    /// Before this tab of its session's group (a drop on the strip).
    Before(TabId),
    /// At its session's group's end.
    End,
}

/// One group of the strip, as the window draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// Its session, or `None` for this window's own tabs (settings).
    pub place: Option<Place>,
    /// Its label: the session's name, then the machine's after ` · `
    /// where it isn't this machine; empty for the window's own.
    pub label: Option<Said>,
    /// Its tabs, in order.
    pub tabs: Vec<TabId>,
    /// Shown from the launch cache: its machine hasn't answered since
    /// launch, so it is dimmed and read-only.
    pub dimmed: bool,
    /// Its machine isn't answering now: the tabs' dots are dulled.
    pub dulled: bool,
    /// A new session whose first terminal is still starting: which
    /// session it is isn't known yet.
    pub starting: bool,
    /// How its machine is reached, for the colour of its dulled dots: the
    /// dulled working colour while it isn't answering, grey while it's
    /// offline, refuses this machine or isn't reached yet.
    pub reach: Reach,
    /// Viewer tabs of this machine in no session's group:
    /// "files · build".
    pub files: Option<MachineId>,
}

impl Workspace {}

/// Session ids of new sessions not started yet start with this.
const PROVISIONAL: &str = "starting:";

/// Whether `place` is a new session's, not started yet.
pub(super) fn is_provisional(place: &Place) -> bool {
    place.session.as_str().starts_with(PROVISIONAL)
}

/// A session whose structure can't be read (its machine keeps a newer
/// build's file): its terminals side by side, read-only, with ids
/// that stay the same for as long as the app runs.
fn read_only_tab(s: &SessionView) -> Vec<STab> {
    use std::hash::{Hash as _, Hasher as _};
    let id = |what: &str, n: usize| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (s.id.as_str(), what, n).hash(&mut h);
        format!("#{:016x}", h.finish() | 1)
    };
    let terminals: Vec<&TerminalId> =
        s.terminals.iter().filter(|t| t.state != TerminalState::Lost).map(|t| &t.id).collect();
    let Some((first, rest)) = terminals.split_first() else { return Vec::new() };
    let pane = |n| SPaneId::parse(&id("pane", n));
    let Some(mut root) = pane(0).map(|p| SNode::pane(p, Some((*first).clone()))) else { return Vec::new() };
    for (n, t) in rest.iter().enumerate() {
        let (Some(split), Some(new)) = (yori_client::SplitId::parse(&id("split", n)), pane(n + 1)) else { break };
        root = SNode::Split {
            id: split,
            axis: SAxis::Right,
            // Each pane the same width: the first part holds n + 1 of n + 2.
            ratio: Ratio::new((n as f32 + 1.0) / (n as f32 + 2.0)).unwrap_or(Ratio::EVEN),
            first: Box::new(root),
            second: Box::new(SNode::pane(new, Some((*t).clone()))),
        };
    }
    STabId::parse(&id("tab", 0)).map(|tab| vec![STab { id: tab, root }]).unwrap_or_default()
}

#[cfg(test)]
mod fork_tests;
#[cfg(test)]
mod start_tests;

#[cfg(test)]
mod saved_tests;

#[cfg(test)]
mod adoption_tests;
#[cfg(test)]
mod emptied_tests;
#[cfg(test)]
mod shown_twice_tests;
#[cfg(test)]
mod tests;
