//! Opening a terminal that runs: in the panes, or in the `terminal` block
//! that shows the agent picked; and choosing one for a block of its own.

use super::super::super::blocks::{Block, Holds, Node, NodeId};
use super::super::super::layout::PaneId;
use super::super::super::machines::{MachineId, Place};
use super::super::Workspace;
use super::super::windows::Shows;
use crate::language::messages::{jump as says, refusals};
use crate::language::{Said, Theirs};
use crate::model::agent_list;
use crate::model::jump::Jump;
use crate::model::layout_card::Asked;
use yori_client::{SessionId, TerminalId};

/// Where a terminal that runs is opened.
enum OpensIn {
    /// The tab that has it, or one of its own.
    Panes,
    /// That `terminal` block.
    Block(NodeId),
}

impl Workspace {
    /// Go to the pane showing `terminal`, or open its session and go
    /// to the pane it got; an agent, to the layout's `terminal` block, if it
    /// has one, changing no tab.
    pub fn open_terminal(&mut self, machine: &str, session: &str, terminal: &str) -> Result<(), Said> {
        let machine = MachineId::new(machine);
        match self.opens_in(&machine, &TerminalId::new(terminal)) {
            Some(OpensIn::Block(node)) => {
                let place = Place::new(machine, SessionId::new(session));
                self.show_in_block(&node, &Shows::Picked, (place, TerminalId::new(terminal)))
            }
            Some(OpensIn::Panes) | None => self.open_in_panes(&machine, session, terminal),
        }
    }

    /// Where `terminal` of `machine` opens in the layout shown: nowhere where
    /// it has neither.
    fn opens_in(&self, machine: &MachineId, terminal: &TerminalId) -> Option<OpensIn> {
        let picked = self.picked_block().map(OpensIn::Block);
        let panes = self.first_block(Block::Panes).map(|_| OpensIn::Panes);
        let is_agent = || agent_list::listed(self).iter().any(|a| &a.machine == machine && &a.terminal == terminal);
        match (picked, panes) {
            (Some(picked), Some(panes)) => Some(if is_agent() { picked } else { panes }),
            (picked, panes) => picked.or(panes),
        }
    }

    /// The block of the layout shown that has the agent picked.
    pub(super) fn picked_block(&self) -> Option<NodeId> {
        let blocks = self.win().terminal_blocks(&self.tree());
        blocks.into_iter().find(|(_, shows)| *shows == Shows::Picked).map(|(node, _)| node)
    }

    /// As [`Workspace::open_terminal`], in the panes whatever it is.
    pub fn open_in_panes(&mut self, machine: &MachineId, session: &str, terminal: &str) -> Result<(), Said> {
        self.place_for(Asked::terminal())?;
        let id = TerminalId::new(terminal);
        let shows = |w: &Workspace| w.panes.showing(machine, &id).find(|pane| w.layout.tab_of(*pane).is_some());
        if shows(self).is_none() {
            self.open_session(session, Some(machine))?;
        }
        if shows(self).is_none() {
            self.open_terminal_tab(machine, session, terminal)?;
        }
        let Some(pane) = shows(self) else { return Err(says::no_such_terminal(Theirs::id(terminal)).into()) };
        self.turn_to(|node| node.block() == Some(Block::Panes));
        self.layout.focus(pane);
        self.relayout();
        self.layout_changed = true;
        Ok(())
    }

    /// `block.open-in-panes`: the terminal of the `terminal` block with the
    /// keyboard, else that of the agent picked, in the panes.
    pub(in super::super) fn open_blocks_terminal_in_panes(&mut self) -> Result<(), Said> {
        let picked = || self.win().block_panes.of(&Shows::Picked);
        let pane = self.chosen_pane().filter(|_| self.chose_a_block()).or_else(picked);
        let shown = pane.and_then(|pane| Some((self.place_of_pane(pane)?.clone(), self.panes.get(&pane)?)));
        let Some((place, shown)) = shown else { return Err(refusals::no_terminal_block().into()) };
        let Some(terminal) = shown.terminal.clone() else { return Err(refusals::no_terminal_block().into()) };
        self.open_in_panes(&place.machine, place.session.as_str(), terminal.as_str())
    }

    /// `node`'s block shows `terminal`, and has the keyboard.
    fn show_in_block(&mut self, node: &NodeId, shows: &Shows, terminal: (Place, TerminalId)) -> Result<(), Said> {
        let (place, id) = &terminal;
        let waits = self.waiting_note(&place.machine).is_some();
        if !waits && self.listed_terminal(&place.machine, id).is_none() {
            return Err(says::no_such_terminal(Theirs::id(id.as_str())).into());
        }
        self.turn_to(|found| found.id == *node);
        let window = self.layout.current();
        let Some(pane) = self.give_block(window, shows, Some(terminal)) else { return Ok(()) };
        self.focus(pane);
        self.attach_in_block(pane);
        Ok(())
    }

    /// `pane`, just given to a `terminal` block, is sized, and attached if it
    /// isn't yet.
    fn attach_in_block(&mut self, pane: PaneId) {
        self.relayout();
        if let Some(place) = self.place_of_pane(pane).cloned() {
            self.attach_if_ready(pane, &place);
        }
        self.keep_machines();
    }

    /// Whatever stacks the first node that is `wanted` is in turn to it, and
    /// what it is folded in unfolds.
    fn turn_to(&mut self, wanted: impl Fn(&Node) -> bool) {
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

    /// `block.choose-terminal`: Jump anywhere, with terminals alone, for the
    /// block `node`, else the one with the keyboard, else the first that shows
    /// a chosen one.
    pub fn choose_terminal(&mut self, node: Option<&str>) -> Result<(), Said> {
        let node = self.block_to_choose_for(node).ok_or_else(refusals::no_block_to_choose_for)?;
        let mut jump = Jump::new(Vec::new(), &self.recent, &self.languages);
        jump.chooses_for = Some(node);
        jump.set_items(self.terminal_items(), &self.recent, &self.languages);
        self.win_mut().jump = Some(jump);
        Ok(())
    }

    /// `block.show-nothing`: the block [`Workspace::choose_terminal`] is about
    /// shows nothing again.
    pub(in super::super) fn show_nothing(&mut self) -> Result<(), Said> {
        let blocks = self.win().terminal_blocks(&self.tree());
        let (_, shows) = self.focused_or_first(blocks).ok_or_else(refusals::no_terminal_block)?;
        self.give_block(self.layout.current(), &shows, None);
        self.relayout();
        Ok(())
    }

    /// `node`'s block shows `terminal` from now on, chosen in Jump anywhere.
    pub fn choose(&mut self, node: &NodeId, terminal: (Place, TerminalId)) -> Result<(), Said> {
        let node = self.block_to_choose_for(Some(node.as_str())).ok_or_else(refusals::no_block_to_choose_for)?;
        self.show_in_block(&node, &self.chosen_for(node.clone()), terminal)
    }

    fn chosen_for(&self, node: NodeId) -> Shows {
        Shows::Chosen { layout: self.win().layout.showing().to_string(), node }
    }

    fn block_to_choose_for(&self, named: Option<&str>) -> Option<NodeId> {
        let blocks = self.win().terminal_blocks(&self.tree());
        let mut chosen = blocks.into_iter().filter(|(_, shows)| *shows != Shows::Picked);
        if let Some(named) = named {
            return chosen.find(|(node, _)| node.as_str() == named).map(|(node, _)| node);
        }
        self.focused_or_first(chosen.collect()).map(|(node, _)| node)
    }

    fn focused_or_first(&self, mut chosen: Vec<(NodeId, Shows)>) -> Option<(NodeId, Shows)> {
        let keyboard = self.chosen_pane();
        let has_it = |(_, shows): &(NodeId, Shows)| keyboard.is_some() && self.win().block_panes.of(shows) == keyboard;
        let at = chosen.iter().position(has_it).unwrap_or(0);
        (!chosen.is_empty()).then(|| chosen.swap_remove(at))
    }
}

#[cfg(test)]
mod tests;
