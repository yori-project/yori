//! The rows of a window's lists, those of each kind of list laid out once,
//! however many lists of it there are.

use super::{Placed, Under, agent_rows, machine_rows, rows_of_agents};
use crate::model::blocks::{Block, Draws};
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Machines with all that is under them.
    Machines,
    /// Machines with their sessions alone.
    Sessions,
    /// Machines with their folders and pins alone.
    Folders,
    /// The agents this window lists.
    WindowsAgents,
    /// Every agent.
    EveryAgent,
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
        Some(match block {
            Block::Machines if draws.without_folders => Kind::Sessions,
            Block::Machines => Kind::Machines,
            Block::Files => Kind::Folders,
            Block::Agents if draws.every_agent => Kind::EveryAgent,
            Block::Agents => Kind::WindowsAgents,
            _ => return None,
        })
    }

    fn rows(self, w: &Workspace) -> Rows {
        #[cfg(test)]
        crate::model::counted::count(|costs| &mut costs.lists_built);
        let (placed, height) = match self {
            Kind::Machines => super::rows(w),
            Kind::Sessions => machine_rows(w, Under { folders: false, sessions: true }),
            Kind::Folders => machine_rows(w, Under { folders: true, sessions: false }),
            Kind::EveryAgent => rows_of_agents(&crate::model::agent_list::unhidden(w)),
            Kind::WindowsAgents => agent_rows(w),
        };
        Rows { placed, height }
    }
}
