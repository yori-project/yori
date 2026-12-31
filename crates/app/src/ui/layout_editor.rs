//! Settings owns the layout editor. Only its window gets the live controls.
mod controls;
mod divider;
mod gestures;
mod input;
mod inspector;
mod landing;
mod menus;
mod overlay;
mod pieces;
mod preview;
mod surface;
#[cfg(test)]
mod tests;
mod toolbar;

use super::canvas::{self, Canvas};
use super::form::Action;
use super::form::controls as form;
use super::scene::Target;
use crate::language::messages::{layout_editor as words, settings};
use crate::language::{Message, Said, Theirs};
use crate::model::blocks::{Block, Holds, Node, NodeId, Side};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::layouts::editor::{BLOCKS, Property, addable};
use crate::model::workspace::{DropdownRow, LayoutMenu as Menu, Workspace};
use controls::Line;
pub(super) use gestures::Held;
pub(super) use landing::draw;
pub(super) use overlay::{Overlay, draw as draw_overlay, placeholder};

/// A hit belongs to the displayed revision, even during a file reload.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    revision: u64,
    action: Press,
    pub(super) draggable: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Press {
    Start,
    DuplicateToEdit,
    Done,
    Dismiss,
    Command(Command),
    Save,
    Undo,
    Select(NodeId),
    Preview(NodeId),
    Surface(NodeId),
    Grip(NodeId),
    Resize(NodeId, Side),
    Dock,
    Menu(Menu),
    ChooseSide(Menu),
    Move(NodeId, NodeId, Side),
    BlockTab,
    PiecesTab,
    Add(NodeId, Block, Side),
    Remove(NodeId),
    Change(NodeId, Property),
    Reorder(NodeId, usize),
    Piece(NodeId, pieces::Change),
}

impl Hit {
    pub(super) fn cursor(&self) -> winit::window::CursorIcon {
        use winit::window::CursorIcon;
        match self.action {
            Press::Dismiss => CursorIcon::Default,
            Press::Resize(_, side) => resize_cursor(side),
            _ if self.draggable => CursorIcon::Grab,
            _ => CursorIcon::Pointer,
        }
    }
}

pub(super) fn resize_cursor(side: Side) -> winit::window::CursorIcon {
    use winit::window::CursorIcon;
    match side {
        Side::Left | Side::Right => CursorIcon::ColResize,
        Side::Top | Side::Bottom => CursorIcon::RowResize,
    }
}

fn target(w: &Workspace, action: Press) -> Target {
    let draggable = match &action {
        Press::Select(id) | Press::Surface(id) | Press::Grip(id) => movable(w, id),
        Press::Resize(..) | Press::Reorder(..) | Press::Dock => true,
        _ => false,
    };
    Target::SettingsAction(Action::Layout(Hit { revision: w.editor_revision(), action, draggable }))
}

fn movable(w: &Workspace, id: &NodeId) -> bool {
    *id != tree(w).id && w.editable_layout()
}

fn tree(w: &Workspace) -> &Node {
    w.win().tree.as_deref().unwrap_or(&w.layouts.yoris)
}

fn selected(w: &Workspace) -> &Node {
    let root = tree(w);
    let selection = w.layouts.copies.editor.selected.as_ref();
    root.walk().find(|n| Some(&n.id) == selection).unwrap_or(root)
}

fn block_title(block: Block) -> Message {
    if block == Block::Panes { words::panes() } else { block.title() }
}

fn title(node: &Node) -> Said {
    match node.block() {
        Some(block) => block_title(block).into(),
        None => Theirs::name(node.id.as_str()).into(),
    }
}

fn parent<'w>(w: &'w Workspace, node: &Node) -> Option<&'w Node> {
    let path = tree(w).path_to(&|n| n.id == node.id);
    let [.., parent, _] = path.as_slice() else { return None };
    parent.nodes().iter().any(|n| n.id == node.id).then_some(*parent)
}

fn add_side(w: &Workspace, node: &Node) -> Side {
    match parent(w, node).map(|n| &n.holds) {
        Some(Holds::Column(_)) => Side::Bottom,
        _ => Side::Right,
    }
}

fn picker(c: &mut Canvas, w: &Workspace, button: Rect) {
    let row = DropdownRow::Layout;
    let open = w.win().dropdown.as_ref().is_some_and(|list| list.row == row);
    let shows = form::Shows { words: &w.dropdown_shows(row), open };
    form::dropdown_at(c, button, settings::layout().into(), form::Dropdown { row, shows });
}
