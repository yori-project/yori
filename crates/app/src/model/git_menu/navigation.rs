//! Moving in the git menu while it's open: the row the keys are on, the
//! submenu open beside its row, and what a key leaves for the window to do.

use super::{Entry, Row, Sub, sub, top};
use crate::model::changes::View;

/// What a key leaves for the window to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// Nothing: the menu moved, or ignored it.
    Stay,
    /// Pick the row the keys are on.
    Pick,
    /// Close the menu.
    Close,
}

/// The git menu, while it's open.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GitMenu {
    /// The row the keys are on, among [`top`]'s.
    pub selected: Option<usize>,
    /// The submenu open beside its row, and the row the keys are on in it.
    pub open: Option<(Sub, Option<usize>)>,
}

impl GitMenu {
    /// The rows the keys move in: the open submenu's, else the menu's own.
    fn level(&self, view: &View) -> Vec<Row> {
        match self.open {
            Some((s, _)) => sub(view, s),
            None => top(view),
        }
    }

    /// Move the selection by one row, past the dimmed ones, wrapping.
    pub fn step(&mut self, view: &View, by: isize) {
        let rows = self.level(view);
        let n = rows.len() as isize;
        let now = match &self.open {
            Some((_, selected)) => *selected,
            None => self.selected,
        };
        let mut at = now.map_or(if by > 0 { -1 } else { n }, |s| s as isize);
        for _ in 0..n {
            at = (at + by).rem_euclid(n);
            if rows[at as usize].reason.is_none() {
                self.select(Some(at as usize));
                return;
            }
        }
    }

    fn select(&mut self, row: Option<usize>) {
        match &mut self.open {
            Some((_, selected)) => *selected = row,
            None => self.selected = row,
        }
    }

    /// Open `sub` beside its row, the keys on its first row that can run
    /// (`keyed`: opened by → or Enter; a hover leaves the keys where they are).
    pub fn open_sub(&mut self, view: &View, s: Sub, keyed: bool) {
        self.selected = top(view).iter().position(|r| r.entry == Entry::Open(s));
        let first = sub(view, s).iter().position(|r| r.reason.is_none());
        self.open = Some((s, first.filter(|_| keyed)));
    }

    /// A key, by its chord's name: the arrows move, → opens the
    /// submenu of the row the keys are on, ← closes it, Escape closes it,
    /// then the menu. What is left for the window to do.
    pub fn key(&mut self, view: &View, key: &str) -> Pressed {
        match key {
            "up" => self.step(view, -1),
            "down" => self.step(view, 1),
            "right" => self.open_selected(view),
            "left" => self.open = None,
            "escape" if self.open.is_none() => return Pressed::Close,
            "escape" => self.open = None,
            "enter" => return Pressed::Pick,
            _ => {}
        }
        Pressed::Stay
    }

    fn open_selected(&mut self, view: &View) {
        if self.open.is_none()
            && let Some(Row { entry: Entry::Open(sub), reason: None, .. }) = self.row(view, None)
        {
            self.open_sub(view, sub, true);
        }
    }

    /// The pointer is over row `index` of the menu's own rows: its submenu
    /// opens beside it, and another's closes.
    pub fn hover(&mut self, view: &View, index: usize) {
        match top(view).get(index).map(|r| r.entry) {
            Some(Entry::Open(s)) if self.open.map(|(open, _)| open) != Some(s) => self.open_sub(view, s, false),
            Some(Entry::Open(_)) | None => {}
            Some(_) => {
                self.open = None;
                self.selected = Some(index);
            }
        }
    }

    /// The row at `index` (`in_sub`: of the open submenu), or the one the
    /// keys are on for `None`.
    pub fn row(&self, view: &View, at: Option<(bool, usize)>) -> Option<Row> {
        let (in_sub, index) = match at {
            Some(at) => at,
            None => match self.open {
                Some((_, selected)) => (true, selected?),
                None => (false, self.selected?),
            },
        };
        let rows = match (in_sub, self.open) {
            (true, Some((s, _))) => sub(view, s),
            (true, None) => return None,
            (false, _) => top(view),
        };
        rows.into_iter().nth(index)
    }
}
