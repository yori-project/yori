//! Sending what a terminal pane's input box holds (gate M5r).

use super::Workspace;
use crate::model::layout::PaneId;

impl Workspace {
    /// Send what the focused pane's input box holds, then `enter` (an
    /// Enter in the program's modes), as one input: the text as a paste
    /// in the program's modes, so the program never gets the Enter
    /// without its text. Not while the pane may not take typing, nor while
    /// a paste is going out: the pane says why and the text stays. The
    /// pane it went to.
    pub fn send_input_box(&mut self, enter: &[u8]) -> Option<PaneId> {
        let pane = self.input_box_in()?;
        if !self.panes.get(&pane).is_some_and(|p| p.status.takes_keys()) {
            self.say("this terminal isn't running: nothing was sent".to_string());
            return None;
        }
        if !self.takes_typing(pane) {
            self.say_keys_go_nowhere(pane);
            return None;
        }
        if self.is_pasting() {
            self.say("a paste is still being sent".to_string());
            return None;
        }
        let p = self.panes.get_mut(&pane)?;
        let text = p.input_box.take_to_send();
        let mut bytes = if text.is_empty() { Vec::new() } else { p.screen.encode_paste(&text) };
        bytes.extend_from_slice(enter);
        self.type_bytes(bytes)
    }
}

#[cfg(test)]
mod tests;
