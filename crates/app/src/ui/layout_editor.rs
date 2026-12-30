//! Settings → Layouts. Each control carries the identity it was drawn for.
mod controls;
mod input;
mod inspector;
mod pieces;
mod preview;

use super::canvas::Canvas;
use super::form::Action;
use super::form::controls as form;
use super::scene::Target;
use crate::language::Theirs;
use crate::language::messages::{layout_editor as words, settings};
use crate::model::blocks::{Block, Node, NodeId};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::layouts::editor::{BLOCKS, Property, addable};
use crate::model::workspace::{DropdownRow, Workspace};
use controls::Line;
pub(super) use input::{Held, block};

/// A hit belongs to the displayed revision, even during a file reload.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    revision: u64,
    action: Press,
}

#[derive(Debug, Clone, PartialEq)]
enum Press {
    Command(Command),
    Save,
    Undo,
    Select(NodeId),
    Preview(NodeId),
    AddMenu,
    Add(NodeId, Block),
    Remove(NodeId),
    Change(NodeId, Property),
    Piece(NodeId, pieces::Change),
}

fn target(w: &Workspace, action: Press) -> Target {
    Target::SettingsAction(Action::Layout(Hit { revision: w.editor_revision(), action }))
}

fn tree(w: &Workspace) -> &Node {
    w.win().tree.as_deref().unwrap_or(&w.layouts.yoris)
}

pub(super) fn draw(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let root = tree(w);
    let editor = &w.layouts.copies.editor;
    let node = root.walk().find(|n| Some(&n.id) == editor.selected.as_ref()).unwrap_or(root);
    let top = actions(c, w, column);
    let below = preview::draw(c, w, Rect { y: top, ..column }, &node.id);
    if !w.editable_layout() {
        return below;
    }
    let top = blocks(c, w, Rect { y: below, ..column }, node);
    inspector::draw(c, w, Rect { y: top, ..column }, node)
}

fn actions(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let row = DropdownRow::Layout;
    let open = w.win().dropdown.as_ref().is_some_and(|list| list.row == row);
    let shows = form::Shows { words: &w.dropdown_shows(row), open };
    let at = form::Place {
        right: column.x + form::field_extent().w,
        y: column.y,
        key: row.key(),
        name: settings::layout().into(),
        under: false,
    };
    form::dropdown(c.s, c.look, c.fonts, at, form::Dropdown { row, shows });
    let mut line = Line::new(Rect { y: column.y + form::CONTROL + 8., ..column });
    let label = if w.editable_layout() { words::duplicate() } else { words::fork() };
    line.button(c, w, label, Press::Command(Command::DuplicateLayout));
    line.button(c, w, words::save_as(), Press::Command(Command::SaveLayoutAs));
    if w.editable_layout() {
        line.button(c, w, words::save(), Press::Save);
        if w.previous_layout().is_some() && !w.editing_layout() {
            line.button(c, w, words::undo(), Press::Undo);
        }
    }
    line.button(c, w, words::reset(), Press::Command(Command::ResetLayout));
    line.bottom()
}

fn blocks(c: &mut Canvas, w: &Workspace, column: Rect, node: &Node) -> f32 {
    let mut line = Line::new(column);
    line.button(c, w, words::add_block(), Press::AddMenu);
    line.button(c, w, words::remove(), Press::Remove(node.id.clone()));
    if w.layouts.copies.editor.adding {
        line = Line::new(Rect { y: line.bottom(), ..column });
        for kind in BLOCKS.into_iter().filter(|kind| addable(tree(w), *kind)) {
            let label = words::add(Theirs::code(kind.as_str()));
            line.button(c, w, label, Press::Add(node.id.clone(), kind));
        }
    }
    line.bottom()
}
