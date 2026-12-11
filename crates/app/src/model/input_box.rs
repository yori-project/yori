//! A terminal pane's input box: text written and edited in the app,
//! drawn at once, and sent to the program whole on Enter, so writing a
//! prompt or a command never waits for the network (gate M5r). The box
//! takes text and the keys that edit it; every other key stays the
//! program's, so an agent's question is answered and Escape stops it with
//! the box open. Nothing here reaches the daemon until it is sent.

use super::chat::composer::Composer;

/// A pane's input box: whether it is open, and what is written in it,
/// kept for the pane's life.
#[derive(Debug, Default)]
pub struct InputBox {
    open: bool,
    text: Composer,
    /// What was last sent, until it is known to have gone nowhere.
    sent: Option<String>,
}

/// What a key does with the box open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKey {
    /// The box took it: typed, edited, or held back from the program.
    Took,
    /// Enter with text written: send it ([`InputBox::take_to_send`]).
    Send,
    /// Not the box's: the program's, as before.
    Program,
}

/// A key as the box sees it.
#[derive(Debug, Clone, Copy)]
pub struct BoxPress<'a> {
    /// Its chord name ("enter", "a", "left"), if it has one.
    pub key: Option<&'a str>,
    /// What it types.
    pub text: &'a str,
    /// Shift is held.
    pub shift: bool,
    /// Ctrl, Super, or an Alt the layout didn't use to type its text, is
    /// held: a key for the program (Alt+B, Ctrl+Left), never an edit.
    pub modified: bool,
    /// A dead key: the start of a composition, which types nothing yet.
    pub dead: bool,
    /// A press, or a repeat of a held key.
    pub stroke: Stroke,
}

/// Whether a key is pressed, or held and repeating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stroke {
    /// Pressed: the box decides whose it is.
    Press,
    /// Repeating: it stays with whoever took its press, so a held
    /// Backspace that empties the box never goes on into the program's
    /// line, and a held Enter sends once.
    Repeat {
        /// The box took its press.
        taken: bool,
    },
}

/// A line key of the app's (⌘←, ⌘→, ⌘⌫ on the Mac), which edits the box
/// while it holds text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKey {
    /// To the start of the caret's line.
    Start,
    /// To its end.
    End,
    /// Delete back to its start.
    DeleteToStart,
}

/// What the box makes of a key, before doing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision<'a> {
    NewLine,
    Edit(&'a str),
    Type,
    Send,
    Program,
    HoldBack,
}

impl InputBox {
    /// Whether the box is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Open the box, or close it: its text is kept either way.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// What is written, and where the caret is.
    pub fn text(&self) -> &Composer {
        &self.text
    }

    /// Put `typed` at the caret (a paste, an input method's text): its
    /// control characters left out but for line breaks. Whether it fits
    /// whole: a text that doesn't is left out.
    pub fn type_text(&mut self, typed: &str) -> bool {
        if !self.text.fits(typed) {
            return false;
        }
        self.text.type_text(typed);
        true
    }

    /// What `press` does with the box open, done if the box takes it.
    pub fn key(&mut self, press: BoxPress) -> BoxKey {
        match self.decide(press) {
            Decision::NewLine => self.text.new_line(),
            Decision::Edit(key) => self.text.key(Some(key), ""),
            Decision::Type => self.text.type_text(press.text),
            Decision::Send => return BoxKey::Send,
            Decision::Program => return BoxKey::Program,
            Decision::HoldBack => {}
        }
        BoxKey::Took
    }

    /// A line key: done, and whether the box took it (it holds text).
    pub fn line_key(&mut self, key: LineKey) -> bool {
        if self.text.text().is_empty() {
            return false;
        }
        match key {
            LineKey::Start => self.text.home(),
            LineKey::End => self.text.end(),
            LineKey::DeleteToStart => self.text.delete_to_line_start(),
        }
        true
    }

    /// Take what is written, to send: the box is empty after, and stays
    /// open. A text of blanks sends nothing but its Enter: empty.
    pub fn take_to_send(&mut self) -> String {
        let text = self.text.take();
        self.sent = Some(text.clone());
        if text.trim().is_empty() { String::new() } else { text }
    }

    /// What was last sent didn't reach the program (refused, or someone
    /// else took the pane first): it is written again, unless something
    /// new is being written.
    pub fn not_delivered(&mut self) {
        if let Some(sent) = self.sent.take() {
            self.text.put_back(&sent);
        }
    }

    fn decide<'a>(&self, press: BoxPress<'a>) -> Decision<'a> {
        let decision = self.decide_press(press);
        match press.stroke {
            Stroke::Press => decision,
            Stroke::Repeat { taken: false } => Decision::Program,
            Stroke::Repeat { taken: true } if matches!(decision, Decision::Send | Decision::Program) => {
                Decision::HoldBack
            }
            Stroke::Repeat { taken: true } => decision,
        }
    }

    /// Whose a pressed key is: text and Shift+Enter are the box's; Enter
    /// and the editing keys while it holds text; every other key, and any
    /// with Ctrl, Super or Alt held, the program's.
    fn decide_press<'a>(&self, press: BoxPress<'a>) -> Decision<'a> {
        match press.key {
            _ if press.dead => Decision::HoldBack,
            _ if press.modified => Decision::Program,
            Some("enter") if press.shift => Decision::NewLine,
            Some(key @ ("enter" | "backspace" | "delete" | "left" | "right" | "home" | "end")) => self.decide_edit(key),
            _ if is_text(press.text) => Decision::Type,
            _ => Decision::Program,
        }
    }

    /// Enter, or an editing key (`key`): the box's while it holds text,
    /// the program's while it is empty.
    fn decide_edit<'a>(&self, key: &'a str) -> Decision<'a> {
        match key {
            _ if self.text.text().is_empty() => Decision::Program,
            "enter" => Decision::Send,
            edit => Decision::Edit(edit),
        }
    }
}

/// Whether `typed` is text to write: something printable, never a key's
/// control character (Tab, Escape, Ctrl's letters).
fn is_text(typed: &str) -> bool {
    !typed.is_empty() && typed.chars().all(|c| !c.is_control())
}

#[cfg(test)]
mod tests;
