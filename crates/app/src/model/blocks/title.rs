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
