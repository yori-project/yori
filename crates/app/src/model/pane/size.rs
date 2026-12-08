//! A pane's size against its terminal's: who sizes it, what is sent to
//! the daemon, and which part of the screen the pane shows.

use super::super::render::crop;
use super::{Pane, Status, clamp};
use yori_client::Size;

impl Pane {
    /// Whether this pane's size is the terminal's: it drives and leads
    /// (D26), so its own screen follows its size at once.
    pub fn sizes_it(&self) -> bool {
        self.presence.leads()
    }

    /// Whether someone else drives (or another window of this pane's
    /// person leads) at another size, bigger than the pane: the pane shows
    /// part of the screen.
    pub fn is_cropped(&self) -> bool {
        !self.sizes_it()
            && (self.terminal_size.cols > self.cells.cols || self.terminal_size.rows > self.cells.rows)
            && matches!(self.status, Status::Live | Status::Unreachable)
    }

    /// The pane is now `cells` big. Driving, its own screen follows at
    /// once; the size to send the daemon, if it changed.
    pub fn set_cells(&mut self, cells: Size) -> Option<Size> {
        let cells = clamp(cells);
        self.cells = cells;
        if !self.is_driving() || !self.status.takes_keys() {
            if self.status == Status::Starting {
                self.terminal_size = cells;
                let _ = self.screen.resize(cells.cols, cells.rows);
            }
            return None;
        }
        // Driving from here while another window of this person leads
        // (D26): the size goes to the daemon, which takes it once this
        // pane leads (it types, or is resized while looked at); meanwhile
        // the pane fits the terminal's size, as a watcher does.
        if !self.presence.lead {
            if self.sent == Some(cells) {
                return None;
            }
            self.sent = Some(cells);
            return Some(cells);
        }
        if self.sent == Some(cells) && self.terminal_size == cells {
            return None;
        }
        self.terminal_size = cells;
        let _ = self.screen.resize(cells.cols, cells.rows);
        self.predict.reset();
        self.sent = Some(cells);
        Some(cells)
    }

    /// Which part of the screen the pane shows, `(first column, first
    /// row)`: all of it when it fits, else the part following the cursor.
    pub fn crop(&self) -> (u16, u16) {
        crop(self.screen.size(), (self.cells.cols, self.cells.rows), self.screen.cursor())
    }

    /// The rows the pane last drew, cropped to the pane, as text.
    pub fn drawn_rows(&self) -> Vec<String> {
        let (left, top) = self.crop();
        let (cols, rows) = (usize::from(self.cells.cols), usize::from(self.cells.rows));
        self.frame.rows.iter().skip(usize::from(top)).take(rows).map(|r| r.plain(usize::from(left), cols)).collect()
    }
}
