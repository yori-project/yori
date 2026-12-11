//! The message being written in a chat's composer: its text and where the
//! caret is, edited by the keys the composer takes. Text only: control
//! characters never go in, line breaks do.

/// The most bytes a message sends (4 KiB of UTF-8).
pub const MOST_SENT: usize = 4096;

/// The most bytes the composer holds: past what a message sends, so a
/// paste too long says so rather than vanishing, and still bounded.
const MOST_HELD: usize = 4 * MOST_SENT;

/// The message being written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Composer {
    text: String,
    /// The caret, as a byte offset at a character boundary.
    caret: usize,
}

impl Composer {
    /// What's written.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where the caret is, in bytes from the start.
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Nothing but blanks is written.
    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// Type `typed` at the caret: its control characters left out but for
    /// line breaks (a paste's `\r\n` as one), as far as the composer holds.
    pub fn type_text(&mut self, typed: &str) {
        let typed = typed.replace("\r\n", "\n").replace('\r', "\n");
        let room = MOST_HELD.saturating_sub(self.text.len());
        let mut kept = String::new();
        for c in typed.chars().filter(|c| *c == '\n' || !c.is_control()) {
            if kept.len() + c.len_utf8() > room {
                break;
            }
            kept.push(c);
        }
        self.text.insert_str(self.caret, &kept);
        self.caret += kept.len();
    }

    /// Start a new line at the caret (Shift+Enter).
    pub fn new_line(&mut self) {
        self.type_text("\n");
    }

    /// Delete the character before the caret.
    pub fn backspace(&mut self) {
        if let Some(c) = self.text[..self.caret].chars().next_back() {
            self.caret -= c.len_utf8();
            self.text.remove(self.caret);
        }
    }

    /// Delete from the start of the caret's line to the caret.
    pub fn delete_to_line_start(&mut self) {
        let start = self.text[..self.caret].rfind('\n').map_or(0, |at| at + 1);
        self.text.replace_range(start..self.caret, "");
        self.caret = start;
    }

    /// Whether `typed` fits whole in what the composer holds.
    pub fn fits(&self, typed: &str) -> bool {
        self.text.len() + typed.len() <= MOST_HELD
    }

    /// Delete the character after the caret.
    pub fn delete(&mut self) {
        if self.caret < self.text.len() {
            self.text.remove(self.caret);
        }
    }

    /// Move the caret one character left.
    pub fn left(&mut self) {
        if let Some(c) = self.text[..self.caret].chars().next_back() {
            self.caret -= c.len_utf8();
        }
    }

    /// Move the caret one character right.
    pub fn right(&mut self) {
        if let Some(c) = self.text[self.caret..].chars().next() {
            self.caret += c.len_utf8();
        }
    }

    /// Move the caret to the start of its line.
    pub fn home(&mut self) {
        self.caret = self.text[..self.caret].rfind('\n').map_or(0, |at| at + 1);
    }

    /// Move the caret to the end of its line.
    pub fn end(&mut self) {
        self.caret = self.text[self.caret..].find('\n').map_or(self.text.len(), |at| self.caret + at);
    }

    /// A key that edits (`key` its name, `text` what it types): Enter
    /// (with Shift) starts a new line, the arrows Left and Right, Home and
    /// End move the caret, Backspace and Delete delete; a key with a name
    /// that does none of these types nothing.
    pub fn key(&mut self, key: Option<&str>, text: &str) {
        match key {
            Some("enter") => self.new_line(),
            Some("backspace") => self.backspace(),
            Some("delete") => self.delete(),
            Some("left") => self.left(),
            Some("right") => self.right(),
            Some("home") => self.home(),
            Some("end") => self.end(),
            Some("tab" | "up" | "down" | "escape" | "pageup" | "pagedown") => {}
            _ => self.type_text(text),
        }
    }

    /// Take what's written, to send: the composer is empty after.
    pub fn take(&mut self) -> String {
        self.caret = 0;
        std::mem::take(&mut self.text)
    }

    /// Put `text` back (a message that wasn't sent), unless something new
    /// was written meanwhile.
    pub fn put_back(&mut self, text: &str) {
        if self.text.is_empty() {
            self.type_text(text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_editing_and_moving_the_caret() {
        let mut c = Composer::default();
        c.type_text("helo");
        c.left();
        c.type_text("l");
        assert_eq!((c.text(), c.caret()), ("hello", 4));
        c.end();
        c.new_line();
        c.type_text("wörld");
        c.home();
        assert_eq!(c.caret(), 6);
        c.delete();
        assert_eq!(c.text(), "hello\nörld");
        c.end();
        c.backspace();
        assert_eq!(c.text(), "hello\nörl");
        c.left();
        c.left();
        c.backspace();
        assert_eq!((c.text(), c.caret()), ("hello\nrl", 6));
    }

    #[test]
    fn control_characters_never_go_in_and_line_breaks_do() {
        let mut c = Composer::default();
        c.type_text("a\u{1b}[31mb\r\nc\td\u{7}");
        assert_eq!(c.text(), "a[31mb\ncd");
    }

    #[test]
    fn taking_empties_it_and_putting_back_waits_for_an_empty_composer() {
        let mut c = Composer::default();
        c.type_text("first");
        assert_eq!(c.take(), "first");
        assert!(c.is_blank());
        c.put_back("first");
        assert_eq!(c.text(), "first");
        c.type_text(" more");
        c.put_back("other");
        assert_eq!(c.text(), "first more");
    }

    #[test]
    fn it_holds_a_bounded_amount() {
        let mut c = Composer::default();
        c.type_text(&"x".repeat(MOST_HELD + 10));
        assert_eq!(c.text().len(), MOST_HELD);
        c.type_text("more");
        assert_eq!(c.text().len(), MOST_HELD);
    }
}
