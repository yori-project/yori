//! What a write of the saved state carries forward of the state it last
//! read or wrote: everything a later release of its format wrote that this
//! release doesn't understand, written back as it was.
//!
//! - The keys a struct doesn't know go back on the item at the same key
//!   in what is written (a list's item by its key, a tab's part by its
//!   id); an item this release removed is gone with them.
//! - A tab this release can't show stays in its session's layout, in its
//!   place: after the tab it followed when read, or after the nearest
//!   earlier one still there, else first. So do a window's references to
//!   it, and its focus. A session's layout goes when this release no
//!   longer writes one, its kept tabs with it (the session ended, or its
//!   machine was forgotten); the workspace writes one, with no tab of its
//!   own if need be, while its session lasts.
//! - A tab shown (`selected`) that names a kept tab stays while this
//!   release writes none there, as it does until the person picks another.
//! - A word this release can't read stays while it writes the default,
//!   which is how it read that word.
//! - What this release writes at the key of something it kept without
//!   understanding replaces it, and says so in the notes returned, so no
//!   change is dropped silently.

mod block_views;
mod layout_changes;

use super::{
    CTab, Saved, SavedAppWindow, SavedClose, SavedFiles, SavedFocus, SavedGroup, SavedLayout, SavedPlace, SavedTabRef,
    SavedViewer, SavedWindow,
};
use crate::model::cache::tab::CNode;
use std::collections::HashMap;
use yori_proto::keeping::{OrUnknown, OtherKeys};

/// `new`, as this release would write it, with what `last` (the layout
/// last read or written) holds that this release doesn't understand; and
/// a note for each such thing that `new` replaced.
pub(super) fn carried(mut new: Saved, last: &Saved) -> (Saved, Vec<String>) {
    let mut notes = Vec::new();
    new.other = last.other.clone();
    carry_window(&mut new.window, &last.window, &mut notes);
    carry_keyed(&mut new.groups, &last.groups, &mut notes);
    carry_keyed(&mut new.hidden, &last.hidden, &mut notes);
    carry_files(&mut new.files, &last.files, &mut notes);
    carry_layouts(&mut new.layouts, &last.layouts, &mut notes);
    let kept = KeptTabs::of(&new.layouts);
    carry_selected(&mut new.selected, &last.selected, &kept, "the tab shown", &mut notes);
    new.focus = carry_refs(std::mem::take(&mut new.focus), &last.focus, &kept, &mut notes);
    carry_app_windows(&mut new.windows, &last.windows, &kept, &mut notes);
    carry_keyed(&mut new.browsers, &last.browsers, &mut notes);
    carry_keyed(&mut new.closing, &last.closing, &mut notes);
    (new, notes)
}

/// The tabs the layouts written keep without understanding them, by
/// machine, session and id.
struct KeptTabs(Vec<TabKey>);

/// A tab's machine, session and id.
pub(super) type TabKey = (String, String, String);

impl KeptTabs {
    fn of(layouts: &[SavedLayout]) -> KeptTabs {
        let kept = layouts.iter().flat_map(|l| {
            l.tabs
                .iter()
                .filter(|tab| matches!(tab, OrUnknown::Unknown(_)))
                .filter_map(tab_id)
                .map(|id| (l.machine.clone(), l.session.clone(), id.to_string()))
        });
        KeptTabs(kept.collect())
    }

    fn names(&self, item: &impl NamesTab) -> bool {
        self.0.contains(&item.tab_key())
    }
}

/// An item that names a session's tab.
pub(super) trait NamesTab {
    fn tab_key(&self) -> TabKey;
}

impl NamesTab for SavedTabRef {
    fn tab_key(&self) -> TabKey {
        (self.machine.clone(), self.session.clone(), self.tab.clone())
    }
}

impl NamesTab for SavedFocus {
    fn tab_key(&self) -> TabKey {
        (self.machine.clone(), self.session.clone(), self.tab.clone())
    }
}

/// `new`'s references to tabs, each with what the one at its key in
/// `last` holds that this release doesn't understand, and every one of
/// `last`'s that names a kept tab put back in its place. One at the same
/// key names the same tab, so nothing is lost by keeping `new`'s.
fn carry_refs<T: Keyed + NamesTab + Clone>(
    mut new: Vec<T>,
    last: &[T],
    kept: &KeptTabs,
    notes: &mut Vec<String>,
) -> Vec<T> {
    carry_keyed(&mut new, last, notes);
    kept_in_place(new, last, |r| Some(r.tab_key()), |r| kept.names(r), |_| {})
}

/// The tab shown: one `last` showed that is kept stays while `new` shows
/// none, as the workspace writes until the person picks another; one
/// picked here replaces it, noted.
fn carry_selected(
    new: &mut Option<SavedTabRef>,
    last: &Option<SavedTabRef>,
    kept: &KeptTabs,
    what: &str,
    notes: &mut Vec<String>,
) {
    let Some(old) = last.as_ref().filter(|old| kept.names(*old)) else {
        carry_one(new, last, notes);
        return;
    };
    match new {
        None => *new = last.clone(),
        Some(_) => notes.push(format!(
            "{what}, the tab {} of session {} on {} as a later Yori kept it, was replaced by the one picked here",
            old.tab, old.session, old.machine
        )),
    }
}

/// Each window written gets what the window at its id held that this
/// release doesn't understand, its references to kept tabs and the kept
/// tab it showed.
fn carry_app_windows(new: &mut [SavedAppWindow], last: &[SavedAppWindow], kept: &KeptTabs, notes: &mut Vec<String>) {
    for window in new {
        let Some(old) = last.iter().find(|old| old.id == window.id) else { continue };
        window.other = old.other.clone();
        layout_changes::carry(window, old, notes);
        carry_keyed(&mut window.block_terminals, &old.block_terminals, notes);
        carry_keyed(&mut window.block_tabs, &old.block_tabs, notes);
        carry_keyed(&mut window.stack_turns, &old.stack_turns, notes);
        window.tabs = carry_refs(std::mem::take(&mut window.tabs), &old.tabs, kept, notes);
        let what = format!("the tab window {} shows", window.id);
        carry_selected(&mut window.selected, &old.selected, kept, &what, notes);
    }
}

/// An item of a keyed list: which item it is, and what is carried onto it
/// from the item at its key in the layout last read or written.
trait Keyed {
    /// Whether `other` is the item at its key.
    fn same_key(&self, other: &Self) -> bool;

    /// Carry onto it what `last`, the item at its key, holds that this
    /// release doesn't understand.
    fn carry(&mut self, last: &Self, notes: &mut Vec<String>);
}

/// Each item of `new` gets what the item at its key in `last` holds that
/// this release doesn't understand.
fn carry_keyed<T: Keyed>(new: &mut [T], last: &[T], notes: &mut Vec<String>) {
    for item in new {
        if let Some(old) = last.iter().find(|old| old.same_key(item)) {
            item.carry(old, notes);
        }
    }
}

/// As [`carry_keyed`], for one item or none.
fn carry_one<T: Keyed>(new: &mut Option<T>, last: &Option<T>, notes: &mut Vec<String>) {
    if let (Some(item), Some(old)) = (new.as_mut(), last.as_ref())
        && old.same_key(item)
    {
        item.carry(old, notes);
    }
}

fn carry_window(new: &mut SavedWindow, last: &SavedWindow, notes: &mut Vec<String>) {
    new.other = last.other.clone();
    kept_unless_chosen(&mut new.diff_layout, &last.diff_layout, "the changes view's layout", notes);
    kept_unless_chosen(&mut new.agents_order, &last.agents_order, "the Agents view's order", notes);
    kept_unless_chosen(&mut new.sandbox_visibility, &last.sandbox_visibility, "the sandbox sidebar visibility", notes);
}

/// A word this release can't read stays while `new` is the default (none),
/// as this release read it; a choice made here replaces it, noted.
fn kept_unless_chosen<T: Clone>(
    new: &mut Option<OrUnknown<T>>,
    last: &Option<OrUnknown<T>>,
    what: &str,
    notes: &mut Vec<String>,
) {
    let Some(OrUnknown::Unknown(word)) = last else { return };
    match new {
        None => *new = last.clone(),
        Some(_) => notes.push(format!("{what}, {word} as a later Yori chose it, was replaced by the one chosen here")),
    }
}

fn carry_files(new: &mut SavedFiles, last: &SavedFiles, notes: &mut Vec<String>) {
    new.other = last.other.clone();
    carry_keyed(&mut new.collapsed, &last.collapsed, notes);
    carry_keyed(&mut new.viewers, &last.viewers, notes);
}

/// Each layout written gets what its session's last one held that this
/// release doesn't understand, its kept tabs among it; one left with no
/// tab at all goes. A session's last layout that `new` lacks goes whole.
fn carry_layouts(new: &mut Vec<SavedLayout>, last: &[SavedLayout], notes: &mut Vec<String>) {
    carry_keyed(new, last, notes);
    new.retain(|l| !l.tabs.is_empty());
}

impl Keyed for SavedLayout {
    fn same_key(&self, other: &Self) -> bool {
        (&self.machine, &self.session) == (&other.machine, &other.session)
    }

    fn carry(&mut self, last: &Self, notes: &mut Vec<String>) {
        self.other = last.other.clone();
        for tab in self.tabs.iter_mut() {
            if let OrUnknown::Known(tab) = tab
                && let Some(OrUnknown::Known(old)) = last.tabs.iter().find(|old| tab_id(old) == Some(&tab.id))
            {
                carry_tab(tab, old);
            }
        }
        let tabs = std::mem::take(&mut self.tabs);
        let unknown = |tab: &OrUnknown<CTab>| matches!(tab, OrUnknown::Unknown(_));
        let id = |tab: &OrUnknown<CTab>| tab_id(tab).map(str::to_string);
        self.tabs = kept_in_place(tabs, &last.tabs, id, unknown, |tab| {
            notes.push(format!(
                "the tab {} of session {} on {}, as a later Yori kept it, was replaced by this one's",
                tab_id(tab).unwrap_or_default(),
                self.session,
                self.machine
            ))
        });
    }
}

/// `tab` with the keys `last`, the tab at its id, and each of its parts
/// at the same id, hold that this release doesn't know.
fn carry_tab(tab: &mut CTab, last: &CTab) {
    tab.other = last.other.clone();
    let mut by_id = HashMap::new();
    parts_by_id(&last.root, &mut by_id);
    carry_parts(&mut tab.root, &by_id);
}

fn parts_by_id<'a>(node: &'a CNode, out: &mut HashMap<&'a str, &'a OtherKeys>) {
    out.insert(node.id(), node.other());
    if let CNode::Split { first, second, .. } = node {
        parts_by_id(first, out);
        parts_by_id(second, out);
    }
}

fn carry_parts(node: &mut CNode, by_id: &HashMap<&str, &OtherKeys>) {
    match node {
        CNode::Pane { id, other, .. } => {
            if let Some(kept) = by_id.get(id.as_str()) {
                *other = (*kept).clone();
            }
        }
        CNode::Split { id, other, first, second, .. } => {
            if let Some(kept) = by_id.get(id.as_str()) {
                *other = (*kept).clone();
            }
            carry_parts(first, by_id);
            carry_parts(second, by_id);
        }
    }
}

/// A tab's id: a kept one's as it was written, if it has one.
pub(super) fn tab_id(tab: &OrUnknown<CTab>) -> Option<&str> {
    match tab {
        OrUnknown::Known(tab) => Some(&tab.id),
        OrUnknown::Unknown(value) => value.get("id").and_then(serde_json::Value::as_str),
    }
}

/// `new`'s items with every item of `last` that is `kept` put back in its
/// place: after the item it followed in `last`, or the nearest earlier one
/// still there, else first. Items are matched by `key`; one `new` has an
/// item at the key of is replaced by it: `replaced` is told of the kept one.
fn kept_in_place<T: Clone, K: PartialEq>(
    new: Vec<T>,
    last: &[T],
    key: impl Fn(&T) -> Option<K>,
    kept: impl Fn(&T) -> bool,
    mut replaced: impl FnMut(&T),
) -> Vec<T> {
    // Each item, and the place in `last` of the item at its key, if any.
    let mut out: Vec<(Option<usize>, T)> = new
        .into_iter()
        .map(|item| {
            let at = key(&item).and_then(|k| last.iter().position(|old| key(old).as_ref() == Some(&k)));
            (at, item)
        })
        .collect();
    for (at, old) in last.iter().enumerate().filter(|(_, old)| kept(old)) {
        if let Some(k) = key(old)
            && out.iter().any(|(_, item)| key(item).as_ref() == Some(&k))
        {
            replaced(old);
            continue;
        }
        let after = (0..at).rev().find_map(|before| out.iter().position(|(from, _)| *from == Some(before)));
        out.insert(after.map_or(0, |p| p + 1), (Some(at), old.clone()));
    }
    out.into_iter().map(|(_, item)| item).collect()
}

impl Keyed for SavedPlace {
    fn same_key(&self, other: &Self) -> bool {
        (&self.machine, &self.session) == (&other.machine, &other.session)
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other = last.other.clone();
    }
}

impl Keyed for SavedTabRef {
    fn same_key(&self, other: &Self) -> bool {
        (&self.machine, &self.session, &self.tab) == (&other.machine, &other.session, &other.tab)
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other = last.other.clone();
    }
}

impl Keyed for SavedFocus {
    fn same_key(&self, other: &Self) -> bool {
        (&self.machine, &self.session, &self.tab) == (&other.machine, &other.session, &other.tab)
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other = last.other.clone();
    }
}

impl Keyed for SavedGroup {
    fn same_key(&self, other: &Self) -> bool {
        (&self.machine, &self.group) == (&other.machine, &other.group)
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other = last.other.clone();
    }
}

impl Keyed for SavedViewer {
    fn same_key(&self, other: &Self) -> bool {
        (&self.machine, &self.path) == (&other.machine, &other.path)
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other = last.other.clone();
    }
}

impl Keyed for SavedClose {
    fn same_key(&self, other: &Self) -> bool {
        (&self.machine, &self.terminal) == (&other.machine, &other.terminal)
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other = last.other.clone();
    }
}

impl Keyed for crate::model::browser::state::SavedBrowser {
    fn same_key(&self, other: &Self) -> bool {
        self.id == other.id
    }

    fn carry(&mut self, last: &Self, _: &mut Vec<String>) {
        self.other = last.other.clone();
    }
}

#[cfg(test)]
mod changes;
#[cfg(test)]
mod tests;
