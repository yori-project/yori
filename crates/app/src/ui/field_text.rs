//! What is typed in a one-line field: its text and its caret, or the start
//! of it selected (a file's name without its extension, to be renamed).

use std::ops::Range;

/// The most characters a field takes.
const MOST: usize = 128;

/// The text of a field and where the next character goes in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct FieldText {
    text: String,
    /// The caret, in bytes from the start: always between characters.
    caret: usize,
    /// Everything before the caret is selected: what is typed replaces it.
    selected: bool,
}

impl FieldText {
    /// `text`, the caret after it.
    pub(super) fn new(text: String) -> FieldText {
        FieldText { caret: text.len(), text, selected: false }
    }

    /// `text` with its first `end` bytes selected.
    pub(super) fn with_start_selected(text: String, end: usize) -> FieldText {
        FieldText { text, caret: end, selected: end > 0 }
    }

    pub(super) fn as_str(&self) -> &str {
        &self.text
    }

    pub(super) fn caret(&self) -> usize {
        self.caret
    }

    pub(super) fn is_start_selected(&self) -> bool {
        self.selected
    }

    /// Put `typed` at the caret, in place of what is selected, without its
    /// control characters and as far as there is room. Whether any went in.
    pub(super) fn insert(&mut self, typed: &str) -> bool {
        let mut typed = typed.chars().filter(|c| !c.is_control()).peekable();
        if typed.peek().is_none() {
            return false;
        }
        self.remove_selected();
        let room = MOST.saturating_sub(self.text.chars().count());
        let typed: String = typed.take(room).collect();
        self.text.insert_str(self.caret, &typed);
        self.caret += typed.len();
        true
    }

    /// Edit it, or move its caret, as `key` does. Whether it is such a key.
    pub(super) fn press(&mut self, key: &str) -> bool {
        match key {
            "backspace" | "delete" if self.selected => self.remove_selected(),
            "backspace" => self.remove(self.before()..self.caret),
            "delete" => self.remove(self.caret..self.after()),
            _ => match self.moved_by(key) {
                Some(caret) => self.move_to(caret),
                None => return false,
            },
        }
        true
    }

    /// Where `key` moves the caret, if it is one that does.
    fn moved_by(&self, key: &str) -> Option<usize> {
        Some(match key {
            "left" if self.selected => 0,
            "left" => self.before(),
            "right" if self.selected => self.caret,
            "right" => self.after(),
            "home" => 0,
            "end" => self.text.len(),
            _ => return None,
        })
    }

    fn move_to(&mut self, caret: usize) {
        self.caret = caret;
        self.selected = false;
    }

    fn remove(&mut self, characters: Range<usize>) {
        self.caret = characters.start;
        self.text.replace_range(characters, "");
    }

    fn remove_selected(&mut self) {
        if std::mem::take(&mut self.selected) {
            self.text.replace_range(..self.caret, "");
            self.caret = 0;
        }
    }

    /// Where the character before the caret starts.
    fn before(&self) -> usize {
        self.text[..self.caret].char_indices().next_back().map_or(0, |(at, _)| at)
    }

    /// Where the character after the caret ends.
    fn after(&self) -> usize {
        self.caret + self.text[self.caret..].chars().next().map_or(0, char::len_utf8)
    }
}

#[cfg(test)]
mod tests {
    use super::FieldText;

    fn typed(mut field: FieldText, keys: &[&str]) -> String {
        for key in keys {
            if !field.press(key) {
                field.insert(key);
            }
        }
        field.as_str().to_string()
    }

    #[test]
    fn typing_over_a_files_stem_keeps_its_extension() {
        let main = || FieldText::with_start_selected("main.rs".into(), 4);
        assert_eq!(typed(main(), &["a", "p", "p"]), "app.rs");
        assert_eq!(typed(main(), &["app"]), "app.rs", "all at once, as a paste or an input method");
        assert_eq!(typed(main(), &["backspace", "a", "p"]), "ap.rs");
    }

    #[test]
    fn the_caret_reaches_the_extension() {
        let main = || FieldText::with_start_selected("main.rs".into(), 4);
        assert_eq!(typed(main(), &["end", "backspace", "backspace", "py"]), "main.py");
        assert_eq!(typed(main(), &["right", "s"]), "mains.rs");
        assert_eq!(typed(main(), &["home", "delete", "M"]), "Main.rs");
    }

    #[test]
    fn it_edits_whole_characters() {
        let name = || FieldText::new("aé語".into());
        assert_eq!(typed(name(), &["backspace", "backspace"]), "a");
        assert_eq!(typed(name(), &["left", "left", "delete"]), "a語");
        assert_eq!(typed(name(), &["home", "left", "backspace", "x"]), "xaé語");
        assert_eq!(typed(name(), &["delete", "right"]), "aé語");
    }

    #[test]
    fn it_takes_no_control_characters_and_only_so_much() {
        assert_eq!(typed(FieldText::default(), &["a\nb\t"]), "ab");
        assert_eq!(typed(FieldText::default(), &[&"x".repeat(200)]).len(), 128);
        let mut selected = FieldText::with_start_selected("main.rs".into(), 4);
        assert!(!selected.insert("\n"));
        assert_eq!(selected.as_str(), "main.rs", "nothing typed replaces nothing");
    }
}
