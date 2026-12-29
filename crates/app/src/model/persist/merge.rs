//! An older version was used: its `layout.json` and the state it doesn't
//! know of made one, by window id, then by session.
//!
//! Used on the latest copy, it had everything, so what it wrote is what the
//! person did; only what it can't hold comes from the state. Used on a
//! stale one, it lacked what came after, and nothing says whether a tab it
//! doesn't have was closed there or never known. Then too much is put back
//! rather than too little.

use super::carry::{NamesTab as _, TabKey, carried, tab_id};
use super::{Saved, SavedAppWindow, SavedFiles, SavedLayout, SavedPlace, SavedViewer, SavedWindow, VERSION};
use crate::model::browser::state::SavedBrowser;
use crate::model::cache::tab::{CNode, CTab};
use crate::model::layout::MAX_WINDOWS;
use crate::model::viewer::MAX_VIEWERS;
use std::collections::BTreeSet;
use yori_proto::keeping::OrUnknown;

/// Which copy an older version was used on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UsedOn {
    /// The one of the state's own save.
    TheLatest,
    /// One from before it.
    AStale,
}

/// The two as one.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Merged {
    pub saved: Saved,
    pub left_out: LeftOut,
}

/// How many of what both have didn't fit in one app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct LeftOut {
    /// Windows. Their tabs are still in their sessions' layouts, so they are
    /// drawn in the windows there are.
    pub windows: usize,
    /// Open files.
    pub files: usize,
}

/// `state` and what an older version made of `copy`, as one.
pub(super) fn merged(state: &Saved, copy: Saved, used: UsedOn) -> Merged {
    let mut new = match used {
        UsedOn::TheLatest => {
            let windows = windows_put_back(&tabs_not_drawn_there(state, &copy), copy.windows.clone());
            Saved { windows: with_windows_without_tabs(state, windows), ..copy }
        }
        UsedOn::AStale => put_back(state, copy),
    };
    new.window.warned_layouts.clone_from(&state.window.warned_layouts);
    new.window.low_contrast.clone_from(&state.window.low_contrast);
    let files = new.files.viewers.len().saturating_sub(MAX_VIEWERS);
    new.files.viewers.truncate(MAX_VIEWERS);
    let without_tabs = |id: &str| state.windows.iter().any(|w| w.id == id && !state.holds_tabs(w));
    new.drop_windows_without_tabs(without_tabs);
    // Back to front: the ones in front are kept.
    let windows = new.windows.len().saturating_sub(MAX_WINDOWS);
    new.windows.drain(..windows);
    for window in &mut new.windows {
        if let Some(mine) = state.windows.iter().find(|mine| mine.id == window.id) {
            window.layout.clone_from(&mine.layout);
            window.layout_changes.clone_from(&mine.layout_changes);
            window.block_terminals.clone_from(&mine.block_terminals);
            window.block_tabs.clone_from(&mine.block_tabs);
            window.stack_turns.clone_from(&mine.stack_turns);
        }
    }
    // A window's layout, and the keys an older version doesn't know, are the
    // state's. What it kept without understanding it wrote
    // back as it was, so nothing noted as replaced has changed.
    Merged { saved: carried(new, state).0, left_out: LeftOut { windows, files } }
}

/// `state`'s windows that `copy` has too, each with those of its tabs that
/// are still in `copy`'s layouts. An older version that quit before a
/// machine answered had drawn none of its tabs, and lists them in no window.
fn tabs_not_drawn_there(state: &Saved, copy: &Saved) -> Vec<SavedAppWindow> {
    let there: BTreeSet<TabKey> = copy
        .layouts
        .iter()
        .flat_map(|l| l.tabs.iter().filter_map(tab_id).map(|id| (l.machine.clone(), l.session.clone(), id.to_string())))
        .collect();
    let mut windows = state.windows.clone();
    windows.retain(|w| copy.windows.iter().any(|theirs| theirs.id == w.id));
    for window in &mut windows {
        window.tabs.retain(|t| there.contains(&t.tab_key()));
        window.selected.take_if(|t| !there.contains(&t.tab_key()));
    }
    windows
}

/// `windows`, behind them those of `state` that have no tab: an older
/// version closes such a window as it opens, not the person.
fn with_windows_without_tabs(state: &Saved, windows: Vec<SavedAppWindow>) -> Vec<SavedAppWindow> {
    let gone = |w: &&SavedAppWindow| !windows.iter().any(|kept| kept.id == w.id) && !state.holds_tabs(w);
    state.windows.iter().filter(gone).cloned().chain(windows.iter().cloned()).collect()
}

/// `copy` with everything `state` has and it lacks.
fn put_back(state: &Saved, copy: Saved) -> Saved {
    let tabs = if copy.tabs.is_empty() { (state.tabs.clone(), state.active) } else { (copy.tabs, copy.active) };
    Saved {
        version: if tabs.0.is_empty() { VERSION } else { super::PART_1 },
        required: copy.required,
        window: SavedWindow {
            machine_order: with_others(copy.window.machine_order, &state.window.machine_order, |a, b| a == b),
            quick_start_pending: copy.window.quick_start_pending && state.window.quick_start_pending,
            preferred_agent_asked: copy.window.preferred_agent_asked || state.window.preferred_agent_asked,
            ..copy.window
        },
        groups: with_others(copy.groups, &state.groups, same_place),
        // Hidden in both, or it may have been shown again since.
        hidden: copy.hidden.into_iter().filter(|p| state.hidden.iter().any(|q| same_place(p, q))).collect(),
        selected: copy.selected.or_else(|| state.selected.clone()),
        focus: with_others(state.focus.clone(), &copy.focus, |a, b| a.tab_key() == b.tab_key()),
        tabs: tabs.0,
        active: tabs.1,
        files: SavedFiles { viewers: with_others(copy.files.viewers, &state.files.viewers, same_file), ..copy.files },
        layouts: layouts_put_back(&state.layouts, copy.layouts),
        windows: windows_put_back(&state.windows, copy.windows),
        browsers: with_others(copy.browsers, &state.browsers, same_page),
        // The older version had those panes back, and they may be in use.
        closing: Vec::new(),
        other: copy.other,
    }
}

/// `items`, then those of `others` that are the `same` as none of them.
fn with_others<T: Clone>(mut items: Vec<T>, others: &[T], same: impl Fn(&T, &T) -> bool) -> Vec<T> {
    let more: Vec<T> = others.iter().filter(|other| !items.iter().any(|item| same(item, other))).cloned().collect();
    items.extend(more);
    items
}

fn same_place(a: &SavedPlace, b: &SavedPlace) -> bool {
    (&a.machine, &a.session) == (&b.machine, &b.session)
}

fn same_file(a: &SavedViewer, b: &SavedViewer) -> bool {
    (&a.machine, &a.path) == (&b.machine, &b.path)
}

/// By what they show: a browser's id is counted anew in each run.
fn same_page(a: &SavedBrowser, b: &SavedBrowser) -> bool {
    (&a.mode, &a.url, &a.machine, &a.session, a.port, &a.tabs)
        == (&b.mode, &b.url, &b.machine, &b.session, b.port, &b.tabs)
}

/// Every window of both, `copy`'s in front. A tab stays in the window
/// `copy` has it in; one it has in none goes back to its own in `state`.
fn windows_put_back(state: &[SavedAppWindow], mut copy: Vec<SavedAppWindow>) -> Vec<SavedAppWindow> {
    let placed: BTreeSet<_> = copy.iter().flat_map(|w| &w.tabs).map(|t| t.tab_key()).collect();
    let mut only_in_state = Vec::new();
    for window in state {
        let mut window = window.clone();
        window.tabs.retain(|t| !placed.contains(&t.tab_key()));
        window.selected.take_if(|t| placed.contains(&t.tab_key()));
        match copy.iter_mut().find(|w| w.id == window.id) {
            Some(both) => {
                both.tabs.extend(window.tabs);
                both.selected = both.selected.take().or(window.selected);
            }
            None => only_in_state.push(window),
        }
    }
    only_in_state.into_iter().chain(copy).collect()
}

/// Each session's tabs as `state` has them, then those only `copy` has.
fn layouts_put_back(state: &[SavedLayout], copy: Vec<SavedLayout>) -> Vec<SavedLayout> {
    let mut all = state.to_vec();
    for theirs in copy {
        match all.iter_mut().find(|l| (&l.machine, &l.session) == (&theirs.machine, &theirs.session)) {
            Some(ours) => put_tabs_back(ours, theirs),
            None => all.push(theirs),
        }
    }
    all
}

/// `ours` with the tabs only `theirs` has.
fn put_tabs_back(ours: &mut SavedLayout, theirs: SavedLayout) {
    let there = terminals_in(&theirs.tabs);
    // A terminal is shown once: a tab closed since, its terminal moved into
    // another, comes back without it.
    let shown = terminals_in(&ours.tabs);
    for tab in theirs.tabs {
        if ours.tabs.iter().any(|t| tab_id(t).is_some() && tab_id(t) == tab_id(&tab)) {
            continue;
        }
        match tab {
            OrUnknown::Known(CTab { id, root, other }) => {
                let root = without_terminals(root, &shown);
                ours.tabs.extend(root.map(|root| OrUnknown::Known(CTab { id, root, other })));
            }
            unknown => ours.tabs.push(unknown),
        }
    }
    // A terminal in a split only the older version made is in none of the
    // tabs now. Not known, it gets a tab of its own once it is listed.
    let shown = terminals_in(&ours.tabs);
    let known: BTreeSet<String> = ours.known.drain(..).chain(theirs.known).collect();
    ours.known = known.into_iter().filter(|t| shown.contains(t) || !there.contains(t)).collect();
}

fn terminals_in(tabs: &[OrUnknown<CTab>]) -> BTreeSet<String> {
    fn add(node: &CNode, out: &mut BTreeSet<String>) {
        match node {
            CNode::Pane { terminal, .. } => {
                out.insert(terminal.clone());
            }
            CNode::Split { first, second, .. } => {
                add(first, out);
                add(second, out);
            }
        }
    }
    let mut out = BTreeSet::new();
    for tab in tabs.iter().filter_map(OrUnknown::known) {
        add(&tab.root, &mut out);
    }
    out
}

/// `node` without the panes of `terminals`; none if that is all of it.
fn without_terminals(node: CNode, terminals: &BTreeSet<String>) -> Option<CNode> {
    match node {
        CNode::Pane { ref terminal, .. } => (!terminals.contains(terminal)).then_some(node),
        CNode::Split { id, axis, ratio, first, second, other } => {
            match (without_terminals(*first, terminals), without_terminals(*second, terminals)) {
                (Some(first), Some(second)) => {
                    Some(CNode::Split { id, axis, ratio, first: Box::new(first), second: Box::new(second), other })
                }
                (one, None) | (None, one) => one,
            }
        }
    }
}

#[cfg(test)]
mod tests;
