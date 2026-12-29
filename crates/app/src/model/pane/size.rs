//! A pane's size against its terminal's: who sizes it, and what is sent to
//! the daemon.

use super::{Pane, Status, clamp};
use yori_client::Size;

impl Pane {
    /// Whether this pane's size is the terminal's: it drives and leads
    /// (D26), so its own screen follows its size at once.
    pub fn sizes_it(&self) -> bool {
        self.presence.leads()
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
}
