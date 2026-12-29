//! A pane as one place shows it: which place, and how many cells it has
//! there. Of two places that show one terminal only one sizes it, and the
//! other has its own part of the screen, or room to spare.

use super::super::layout::PaneId;
use super::super::render::crop;
use super::{Pane, Status};
use std::ops::Deref;
use yori_client::Size;

/// A pane in one place.
#[derive(Clone, Copy)]
pub struct SeenPane<'a> {
    /// The pane it is there.
    pub id: PaneId,
    /// How many cells it has there.
    pub cells: Size,
    pane: &'a Pane,
}

impl Deref for SeenPane<'_> {
    type Target = Pane;

    fn deref(&self) -> &Pane {
        self.pane
    }
}

impl Pane {
    /// It as the pane `id` shows it, with `cells` there.
    pub fn seen_in(&self, id: PaneId, cells: Size) -> SeenPane<'_> {
        SeenPane { id, cells, pane: self }
    }

    /// It in the place that sizes it.
    pub fn seen(&self) -> SeenPane<'_> {
        self.seen_in(self.id, self.cells)
    }
}

impl SeenPane<'_> {
    /// The default given to this attachment, shared by all its views.
    pub(crate) fn default_background(&self) -> Option<yori_vt::Rgb> {
        self.pane.setup.colors.background
    }

    /// The attachment whose frame and shaped rows all copies share.
    pub(crate) fn attachment(&self) -> PaneId {
        self.pane.id
    }

    /// Whether the terminal is another's size, bigger than this place: it
    /// shows part of the screen.
    pub fn is_cropped(&self) -> bool {
        let is_smaller = self.terminal_size.cols > self.cells.cols || self.terminal_size.rows > self.cells.rows;
        is_smaller
            && (!self.sizes_it() || self.pane.cells != self.cells)
            && matches!(self.status, Status::Live | Status::Unreachable)
    }

    /// Which part of the screen it shows, `(first column, first row)`: all of
    /// it when it fits, else the part following the cursor.
    pub fn crop(&self) -> (u16, u16) {
        crop(self.screen.size(), (self.cells.cols, self.cells.rows), self.screen.cursor())
    }

    /// The rows it last drew, cropped to this place, as text.
    pub fn drawn_rows(&self) -> Vec<String> {
        let (left, top) = self.crop();
        let (cols, rows) = (usize::from(self.cells.cols), usize::from(self.cells.rows));
        self.frame.rows.iter().skip(usize::from(top)).take(rows).map(|r| r.plain(usize::from(left), cols)).collect()
    }
}
