//! What each block is called on screen.

use super::Block;
use crate::language::Message;
use crate::language::messages::blocks as words;

impl Block {
    /// Its name for people.
    pub fn title(self) -> Message {
        match self {
            Block::Machines => words::machines(),
            Block::Files => words::files(),
            Block::Agents => words::agents(),
            Block::Account => words::account(),
            Block::Tabs => words::tabs(),
            Block::Panes => words::panes(),
            Block::Terminal => words::terminal(),
            Block::Chat => words::chat(),
            Block::Shells => words::shells(),
            Block::Extension => words::extension(),
            Block::Empty => words::empty(),
        }
    }
}

impl super::Places {
    /// Two blocks of the same kind need distinct names in the row and in Jump anywhere.
    pub(crate) fn stack_title(&self, stack: &super::Place, child: &super::Place) -> crate::language::Said {
        let repeated = self.nodes_of(stack).any(|p| p.id != child.id && p.block == child.block);
        match child.block {
            Some(block) if !repeated => block.title().into(),
            _ => crate::language::Theirs::name(child.id.as_str()).into(),
        }
    }
}
