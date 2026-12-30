//! The rows of a window's lists, those of each kind of list laid out once,
//! however many lists of it there are.

use super::{Placed, Under, agents, machine_rows, rows_of_agents};
use crate::model::blocks::{Block, Draws, LayoutPiece, pieces};
use crate::model::workspace::Workspace;
use std::cell::RefCell;
use std::rc::Rc;

/// The rows of one kind of list, top to bottom.
#[derive(Debug, Default)]
pub struct Rows {
    /// Each with its place.
    pub placed: Vec<Placed>,
    /// The height of them all.
    pub height: f32,
}

/// The lists that have the same rows.
#[derive(Debug, PartialEq, Eq)]
struct Kind {
    block: Block,
    pieces: Vec<LayoutPiece>,
    every_agent: bool,
}

/// The rows of `w`'s lists for one pass over them: nothing in `w` can change
/// while this is kept.
pub struct ListRows<'w> {
    w: &'w Workspace,
    built: RefCell<Vec<(Kind, Rc<Rows>)>>,
}

impl<'w> ListRows<'w> {
    /// None laid out yet.
    pub fn of(w: &'w Workspace) -> ListRows<'w> {
        ListRows { w, built: RefCell::default() }
    }

    /// What the rows are of.
    pub fn workspace(&self) -> &'w Workspace {
        self.w
    }

    /// The rows of the list `block`, drawn as `draws` says: none for a block
    /// that is no list.
    pub fn get(&self, block: Block, draws: &Draws) -> Rc<Rows> {
        let Some(kind) = Kind::of(block, draws) else { return Rc::default() };
        let mut built = self.built.borrow_mut();
        if let Some((_, rows)) = built.iter().find(|(of, _)| *of == kind) {
            return rows.clone();
        }
        let rows = Rc::new(kind.rows(self.w));
        built.push((kind, rows.clone()));
        rows
    }
}

impl Kind {
    fn of(block: Block, draws: &Draws) -> Option<Kind> {
        let default = match block {
            Block::Machines => pieces::MACHINES,
            Block::Files => pieces::FILES,
            Block::Agents => pieces::AGENTS,
            _ => return None,
        };
        let mut pieces = draws.pieces.as_deref().unwrap_or(default).to_vec();
        if draws.without_folders {
            pieces.retain(|piece| *piece == LayoutPiece::Sessions);
        }
        Some(Self { block, pieces, every_agent: draws.every_agent })
    }

    fn rows(&self, w: &Workspace) -> Rows {
        #[cfg(test)]
        crate::model::counted::count(|costs| &mut costs.lists_built);
        if self.pieces.is_empty() {
            return Rows::default();
        }
        let (placed, height) = if self.block == Block::Agents {
            let listed = if self.every_agent { crate::model::agent_list::unhidden(w) } else { agents(w) };
            rows_of_agents(&listed, &self.pieces)
        } else {
            machine_rows(w, Under { pieces: &self.pieces, home: self.block == Block::Files })
        };
        Rows { placed, height }
    }
}

impl Rows {
    pub(crate) fn sticky_heading(&self) -> bool {
        matches!(self.placed.first().map(|p| &p.row), Some(super::Row::Section(super::Section::Agents)))
    }
}
