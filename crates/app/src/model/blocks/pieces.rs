//! Names a layout can place, grouped by where they have a meaning.
use super::Block;
use Piece::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Piece {
    Logo,
    Collapse,
    WindowButtons,
    Spacer,
    Icon,
    State,
    Title,
    Folder,
    Branch,
    Diff,
    Ports,
    Bell,
    Cropped,
    Driver,
    Members,
    QuickActions,
    Shells,
    Chat,
    Invite,
    Mic,
    Browser,
    Split,
    Zoom,
    Close,
    Tabs,
    NewTab,
    Jump,
    Avatar,
    Status,
    AddMachine,
    Settings,
    Folders,
    Pins,
    Sessions,
    Heading,
    NeedsYou,
    Finished,
    Working,
    Idle,
    Exited,
}

pub(crate) const HEAD: &[Piece] = &[Logo, Collapse, WindowButtons, Spacer];
pub(crate) const MACHINES: &[Piece] = &[Folders, Pins, Sessions];
pub(crate) const FILES: &[Piece] = &[Folders, Pins];
pub(crate) const AGENTS: &[Piece] = &[Heading, NeedsYou, Finished, Working, Idle, Exited];

pub(crate) fn available(block: Block) -> Option<Vec<Piece>> {
    let own: &[Piece] = match block {
        Block::Panes | Block::Terminal => &[
            Icon,
            State,
            Title,
            Folder,
            Branch,
            Diff,
            Ports,
            Driver,
            Cropped,
            Bell,
            Members,
            QuickActions,
            Shells,
            Chat,
            Invite,
            Mic,
            Browser,
            Split,
            Zoom,
            Close,
        ],
        Block::Tabs => &[Tabs, NewTab, QuickActions, Jump, Mic],
        Block::Account => &[Avatar, Status, AddMachine, Settings],
        Block::Machines => return Some(MACHINES.to_vec()),
        Block::Files => return Some(FILES.to_vec()),
        Block::Agents => return Some(AGENTS.to_vec()),
        _ => return None,
    };
    Some([own, HEAD].concat())
}

impl Piece {
    /// A quick action track has two steps at the same priority.
    pub(crate) fn drops(self) -> &'static [crate::model::panebar::Piece] {
        use crate::model::panebar::Piece as Drop;
        const DROPS: &[(Piece, &[Drop])] = &[
            (Bell, &[Drop::Bell]),
            (Cropped, &[Drop::Cropped]),
            (Folder, &[Drop::Folder]),
            (Diff, &[Drop::Diff]),
            (QuickActions, &[Drop::QuickActionsInline, Drop::QuickActionsMenu]),
            (Members, &[Drop::Members]),
            (Ports, &[Drop::Ports]),
            (Branch, &[Drop::Branch]),
            (Mic, &[Drop::Mic]),
            (Invite, &[Drop::Invite]),
            (Browser, &[Drop::Browser]),
            (Zoom, &[Drop::Zoom]),
            (Split, &[Drop::Split]),
        ];
        DROPS.iter().find(|(piece, _)| *piece == self).map_or(&[], |(_, drops)| *drops)
    }

    pub(crate) fn droppable(self) -> bool {
        !self.drops().is_empty()
    }
}
