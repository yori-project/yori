//! What a person can ask for that needs a place in the window.

use crate::language::Message;
use crate::language::messages::layouts as says;
use crate::model::blocks::Block;

/// Something asked for: its kind alone, never its name.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    /// The block it is shown in.
    pub needs: Block,
    /// What was asked, in English for an agent.
    pub(super) in_words: &'static str,
    /// That there is nowhere for it.
    pub(super) nowhere: Message,
    /// The page's address, where one was asked for: the system's browser has
    /// a place for it. Never copied.
    pub(super) page: Option<String>,
}

impl Asked {
    fn of(needs: Block, in_words: &'static str, nowhere: Message) -> Asked {
        Asked { needs, in_words, nowhere, page: None }
    }

    /// A new terminal, tab or split, or one that runs already.
    pub fn terminal() -> Asked {
        Asked::of(Block::Panes, "open a terminal", says::nowhere_terminal())
    }

    /// An agent to start.
    pub fn agent() -> Asked {
        Asked::of(Block::Panes, "start an agent", says::nowhere_agent())
    }

    /// A conversation to go on with, or a copy of one.
    pub fn conversation() -> Asked {
        Asked::of(Block::Panes, "open a conversation", says::nowhere_conversation())
    }

    /// A file.
    pub fn file() -> Asked {
        Asked::of(Block::Panes, "open a file", says::nowhere_file())
    }

    /// The page at `address`, if it is known yet.
    pub fn page(address: Option<&str>) -> Asked {
        let page = address.map(str::to_string);
        Asked { page, ..Asked::of(Block::Panes, "open a web page", says::nowhere_page()) }
    }

    /// Settings, history, changes, worktrees or the Agents view.
    pub fn view() -> Asked {
        Asked::of(Block::Panes, "open one of Yori's own views", says::nowhere_view())
    }

    /// A tab: another one shown, or one moved to a window.
    pub fn tab() -> Asked {
        Asked::of(Block::Panes, "show a tab", says::nowhere_tab())
    }

    /// The chat.
    pub fn chat() -> Asked {
        Asked::of(Block::Chat, "open the chat", says::nowhere_chat())
    }

    /// The helper shells.
    pub fn shells() -> Asked {
        Asked::of(Block::Shells, "open the helper shells", says::nowhere_shells())
    }

    /// An extension.
    pub fn extension() -> Asked {
        Asked::of(Block::Extension, "open an extension", says::nowhere_extension())
    }

    /// A machine, a pin or a section of the sidebar.
    pub fn machine() -> Asked {
        Asked::of(Block::Machines, "show a machine", says::nowhere_machine())
    }

    /// The sidebar, folded or unfolded.
    pub fn sidebar() -> Asked {
        Asked::of(Block::Machines, "fold or unfold the sidebar", says::nowhere_sidebar())
    }
}
