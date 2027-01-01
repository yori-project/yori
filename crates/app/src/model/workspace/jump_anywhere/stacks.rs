//! Turning to a block, including when the layout leaves out the row of names.

use super::{Item, Target, Workspace};
use crate::language::messages::{layouts, refusals};
use crate::language::{Said, Theirs};
use crate::model::blocks::{Block, Holds, Node, NodeId, Place, Places};

impl Workspace {
    pub(super) fn stack_items(&self) -> Vec<Item> {
        if self.win().tree.is_none() {
            return Vec::new();
        }
        let places = self.outside();
        let mut items = Vec::new();
        for stack in places.drawn.iter().filter(|p| p.kind == Holds::STACK) {
            for child in places.nodes_of(stack) {
                items.push(Item {
                    target: Target::StackNode(child.id.as_str().into()),
                    title: places.stack_title(stack, child),
                    detail: Some(layouts::stack_named(Theirs::name(stack.id.as_str())).into()),
                    key: None,
                    runs: None,
                });
            }
        }
        items
    }

    pub(in super::super) fn turn_stack_command(&mut self, args: &[String]) -> Result<(), Said> {
        let [name] = args else { return Err(refusals::usage(Theirs::code("stack.turn <node>")).into()) };
        let places = self.outside();
        let Some(node) = places.get(name).filter(|node| in_stack(&places, node)) else {
            return Err(layouts::no_stack_child(Theirs::typed(name)).into());
        };
        self.turn_to(|n| n.id == node.id);
        Ok(())
    }

    /// Opening something in a stack brings its block out, leaving other
    /// groups of panes alone when one already has room.
    pub(in super::super) fn reveal_stacked(&mut self, block: Block) {
        if self.outside().first(block).is_some() {
            return;
        }
        let Some(node) = self.first_block(block) else { return };
        self.turn_to(|candidate| candidate.id == node.id);
    }

    /// Whatever stacks the first node that is `wanted` is in turn to it, and
    /// what it is folded in unfolds.
    pub(in super::super) fn turn_to(&mut self, wanted: impl Fn(&Node) -> bool) {
        let tree = self.tree();
        let path = tree.path_to(&wanted);
        for (at, node) in path.iter().enumerate() {
            if let (Holds::Stack(_), Some(shown)) = (&node.holds, path.get(at + 1)) {
                self.turn_stack(node.id.clone(), shown.id.clone());
            }
            if self.outside().get(&node.id).is_some_and(|place| place.folded) {
                self.unfold(&node.id);
            }
        }
    }

    /// A press on a stack name and its Jump anywhere command have the same effect.
    pub fn turn_stack(&mut self, stack: NodeId, node: NodeId) {
        self.win_mut().turn(stack, node.clone());
        self.layout_changed = true;
        if self.several_groups() && self.outside().get(&node).is_some_and(|p| p.block == Some(Block::Panes)) {
            self.focus_group(&node);
        }
    }
}

fn in_stack(places: &Places, node: &Place) -> bool {
    places.around(node).nth(1).is_some_and(|parent| parent.kind == Holds::STACK && parent.layer == node.layer)
}
