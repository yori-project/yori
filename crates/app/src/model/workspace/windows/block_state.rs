//! What a person has changed about a window's blocks, each by its node: how
//! far a list is scrolled, how long a node was dragged, and what is folded,
//! hidden or turned to.

use super::WindowState;
use crate::model::blocks::Holds;
use crate::model::blocks::{Ask, Length, Node, NodeId, SIDEBAR, SIDEBAR_DEFAULT};
use crate::model::layouts::{Changed, Layout, Says};
use std::collections::HashMap;

/// A window's changes to the blocks of the layout it shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BlockState {
    scrolls: HashMap<NodeId, f32>,
    changes: HashMap<(NodeId, Narrowed), Change>,
    turned: HashMap<NodeId, NodeId>,
}

fn default_child(tree: &Node, stack: &NodeId, child: &NodeId) -> Option<NodeId> {
    let node = tree.walk().find(|n| n.id == *stack)?;
    let Holds::Stack(stack) = &node.holds else { return None };
    if !stack.nodes.iter().any(|n| n.id == *child) {
        return None;
    }
    Some(stack.first.as_ref().unwrap_or(&stack.nodes.first()?.id).clone())
}

/// The window width a change was made under, where the node is something else
/// in narrow windows: a drag there is no word on how it is in a wide one.
type Narrowed = Option<u32>;

/// What a person has changed about one node: nothing where it says nothing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Change {
    /// It is folded, or unfolded.
    pub folded: Option<bool>,
    /// It is this long.
    pub len: Option<f32>,
    /// It is hidden, or shown.
    pub hidden: Option<bool>,
    /// It was asked for in a window without room for it: it is at its least
    /// there, until it is folded or has room.
    pub held: bool,
}

impl Change {
    /// What `node` asks for with it, if it isn't as its tree says.
    pub(in super::super) fn ask(self, node: &Node) -> Option<Ask> {
        if self.is_hidden(node) {
            Some(Ask::Closed)
        } else if self.folded.unwrap_or(node.starts_folded) {
            Some(Ask::Folded)
        } else if self.held {
            Some(self.unfolded(node))
        } else {
            self.len.map(Ask::Chosen)
        }
    }

    /// Whether `node` is hidden with it.
    pub(in super::super) fn is_hidden(self, node: &Node) -> bool {
        self.hidden.unwrap_or(node.hidden)
    }

    /// What `node` asks for with it, unfolded whatever room there is.
    pub(in super::super) fn unfolded(self, node: &Node) -> Ask {
        let usual = match node.size {
            Length::Fixed(len) => len,
            Length::Rest(_) | Length::Content { .. } => node.least,
        };
        Ask::Held(self.len.unwrap_or(usual))
    }
}

impl BlockState {
    /// As a window opened from this one has it: nothing in it is scrolled,
    /// or held open without room.
    pub(super) fn opened_again(&self) -> BlockState {
        let mut again = BlockState { scrolls: HashMap::new(), ..self.clone() };
        again.changes.values_mut().for_each(|change| change.held = false);
        again
    }
}

impl BlockState {
    /// `changes` made to a layout's blocks, whose lists are scrolled so far.
    pub(in super::super) fn of<'c>(
        changes: impl Iterator<Item = &'c Changed>,
        scrolls: HashMap<NodeId, f32>,
    ) -> BlockState {
        let mut state = BlockState { scrolls, ..BlockState::default() };
        for Changed { node, below, says } in changes {
            let change = state.changes.entry((node.clone(), below.map(f32::to_bits)));
            match says {
                Says::Size(len) => change.or_default().len = Some(*len),
                Says::Folded(is) => change.or_default().folded = Some(*is),
                Says::Hidden(is) => change.or_default().hidden = Some(*is),
                Says::First(shown) => drop(state.turned.insert(node.clone(), shown.as_str().into())),
            }
        }
        state
    }

    /// The layout's file was edited, from `before` to `after`: what it says
    /// anew goes before what the person changed.
    pub(in super::super) fn forget_edited(&mut self, before: &Layout, after: &Layout) {
        let kept = before.kept(self.changed());
        let mut now = BlockState::of(after.still(&kept), std::mem::take(&mut self.scrolls));
        for (at, change) in self.changes.drain().filter(|(_, change)| change.held) {
            now.changes.entry(at).or_default().held = change.held;
        }
        *self = now;
    }

    /// All of it a layout's file can say, by the nodes' names.
    pub(in super::super) fn changed(&self) -> Vec<Changed> {
        let mut changes: Vec<_> = self.changes.iter().collect();
        changes.sort_by_key(|((node, narrowed), _)| (node.as_str(), *narrowed));
        let each = changes.into_iter().flat_map(|((node, narrowed), change)| {
            let size = change.len.map(Says::Size);
            let said = [size, change.folded.map(Says::Folded), change.hidden.map(Says::Hidden)];
            let below = narrowed.map(f32::from_bits);
            said.into_iter().flatten().map(move |says| Changed { node: node.clone(), below, says })
        });
        let mut turned: Vec<_> = self.turned.iter().collect();
        turned.sort_by_key(|(stack, _)| stack.as_str());
        let turned = turned.into_iter().map(|(stack, node)| Changed {
            node: stack.clone(),
            below: None,
            says: Says::First(node.as_str().into()),
        });
        each.chain(turned).collect()
    }

    /// Every block the person hid shows again.
    pub(in super::super) fn show_all(&mut self) {
        self.changes.values_mut().for_each(|change| change.hidden = None);
    }
}

impl WindowState {
    /// A copy has the same node IDs. Only retire fields which still equal
    /// their submitted values and were expressible at that site.
    pub(in super::super) fn copied_blocks(&self, sent: &[Changed], unsupported: &[Changed]) -> BlockState {
        let current = self.changed();
        let mut blocks = BlockState::of(current.iter(), self.scrolls().clone());
        let saved = BlockState::of(sent.iter().filter(|c| !unsupported.contains(c)), HashMap::new());
        for (key, change) in &mut blocks.changes {
            if let Some(before) = saved.changes.get(key) {
                if before.len == change.len {
                    change.len = None;
                }
                if before.hidden == change.hidden {
                    change.hidden = None;
                }
                if before.folded == change.folded {
                    change.folded = None;
                }
            }
        }
        for (key, change) in &self.blocks.changes {
            if change.held {
                blocks.changes.entry(key.clone()).or_default().held = true;
            }
        }
        if self.tree.is_none() && self.sidebar_asked_open {
            blocks.changes.entry((SIDEBAR.into(), None)).or_default().held = true;
        }
        blocks.turned.retain(|key, value| saved.turned.get(key) != Some(value));
        blocks
    }

    /// How far the list `node` is scrolled, in logical pixels.
    pub fn scroll_of(&self, node: impl AsRef<str>) -> f32 {
        self.blocks.scrolls.iter().find(|(id, _)| id.as_str() == node.as_ref()).map_or(0.0, |(_, scroll)| *scroll)
    }

    /// How far each list that was scrolled is.
    pub fn scrolls(&self) -> &HashMap<NodeId, f32> {
        &self.blocks.scrolls
    }

    /// The list `node` is scrolled to `scroll`.
    pub fn scroll_to(&mut self, node: impl Into<NodeId>, scroll: f32) {
        self.blocks.scrolls.insert(node.into(), scroll);
    }

    /// Each stack that was turned, and the node it shows.
    pub(in super::super) fn blocks_turned(&self) -> impl Iterator<Item = (&NodeId, &NodeId)> {
        self.blocks.turned.iter()
    }

    /// `stack` shows its `node`.
    pub fn turn(&mut self, stack: NodeId, node: NodeId) {
        let Some(first) = self.tree.as_ref().and_then(|tree| default_child(tree, &stack, &node)) else { return };
        if first == node {
            self.blocks.turned.remove(&stack);
        } else {
            self.blocks.turned.insert(stack, node);
        }
    }

    /// What the person changed about `node`.
    pub fn change_of(&self, node: &Node) -> Change {
        if self.is_yoris_sidebar(node) {
            return Change {
                folded: Some(!self.sidebar_visible),
                len: Some(self.sidebar_width),
                hidden: self.blocks.changes.get(&(node.id.clone(), None)).and_then(|c| c.hidden),
                held: self.sidebar_asked_open,
            };
        }
        let made = |narrowed| self.blocks.changes.get(&(node.id.clone(), narrowed)).copied().unwrap_or_default();
        let wide = made(None);
        let Some(below) = node.narrowed_below(self.window.0) else { return wide };
        let here = made(Some(below.to_bits()));
        // The layout's word on narrow windows goes before a change made in a
        // wide one.
        let said = |says: fn(&crate::model::blocks::Narrow) -> bool| {
            node.narrow.iter().any(|narrow| self.window.0 < narrow.below && says(narrow))
        };
        Change {
            folded: here.folded.or(wide.folded.filter(|_| !said(|n| n.folded.is_some()))),
            len: here.len.or(wide.len.filter(|_| !said(|n| n.size.is_some()))),
            hidden: here.hidden.or(wide.hidden.filter(|_| !said(|n| n.hidden.is_some()))),
            held: here.held || wide.held,
        }
    }

    /// The person changed `node` as `change` does.
    pub fn change(&mut self, node: &Node, change: impl FnOnce(&mut Change)) {
        if self.is_yoris_sidebar(node) {
            let mut made = self.change_of(node);
            change(&mut made);
            self.sidebar_visible = made.folded != Some(true);
            self.sidebar_width = made.len.unwrap_or(SIDEBAR_DEFAULT);
            self.sidebar_asked_open = made.held;
            if made.hidden.is_some() {
                self.blocks.changes.entry((node.id.clone(), None)).or_default().hidden = made.hidden;
            }
            return;
        }
        let narrowed = node.narrowed_below(self.window.0).map(f32::to_bits);
        change(self.blocks.changes.entry((node.id.clone(), narrowed)).or_default());
    }

    /// What the person changed about the layout it shows: the sidebar of
    /// Yori's own too, which isn't kept with the other blocks.
    pub(in super::super) fn changed(&self) -> Vec<Changed> {
        let mut changed = self.blocks.changed();
        if self.tree.is_none() {
            let sidebar = |says| Changed { node: SIDEBAR.into(), below: None, says };
            changed.push(sidebar(Says::Size(self.sidebar_width)));
            changed.push(sidebar(Says::Folded(!self.sidebar_visible)));
        }
        changed
    }

    /// Whether `node` is the sidebar of Yori's own layout, whose width and
    /// fold are saved where versions without layouts read them.
    fn is_yoris_sidebar(&self, node: &Node) -> bool {
        self.tree.is_none() && node.id.as_str() == SIDEBAR
    }
}
