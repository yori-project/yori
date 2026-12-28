//! Plain-text search (`viewer.find`) inside an open [`Viewer`]: through a
//! file's lines, or through the words of its Markdown preview while that is
//! what is shown.

use super::{FIND_AS_TYPED_MAX, Viewer, ViewerMode};
use std::borrow::Cow;
use yori_client::find::{Finder, Match, Query};

/// A search in a viewer (`viewer.find`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Find {
    /// What it looks for (plain text, case ignored).
    pub query: String,
    /// Each match, in line order (the client crate's find). In a Markdown
    /// preview a line is one of [`super::MarkdownDoc::texts`].
    pub matches: Vec<Match>,
    /// The match gone to, if any.
    pub current: Option<usize>,
}

impl Find {
    /// The matches on `line`, by their index.
    pub fn on_line(&self, line: usize) -> std::ops::Range<usize> {
        yori_client::find::on_line(&self.matches, line)
    }
}

impl Viewer {
    /// Look for `query` (plain text, case ignored) and go to the first
    /// match at or after the top line; an empty query ends the search.
    pub fn search(&mut self, query: &str) {
        self.look_for(query);
        self.go_to_match();
    }

    /// Search again for what is looked for, in what is shown now.
    pub(super) fn search_again(&mut self) {
        if let Some(find) = self.find.take() {
            self.search(&find.query);
        }
    }

    /// Whether there are words to find in what is shown: a picture has none.
    pub fn can_find(&self) -> bool {
        !self.shows_image_canvas() && self.doc().is_some()
    }

    /// Show the source of a preview that has no words to find.
    pub fn show_text_to_find(&mut self) {
        if !self.is_image() && !self.can_find() {
            self.set_mode(ViewerMode::Source);
        }
    }

    /// Find `query`'s matches, the view left where it is.
    pub(super) fn look_for(&mut self, query: &str) {
        if query.is_empty() {
            self.find = None;
            return;
        }
        let finder = Finder::new(&Query { text: query.to_string(), ..Query::default() });
        // Plain text fails only past the pattern's size bound: then
        // nothing is found.
        let matches = finder.map(|finder| finder.find(&self.lines_to_find_in())).unwrap_or_default();
        let from = if self.shows_markdown_preview() { 0 } else { self.top };
        let current = matches.iter().position(|m| m.line >= from).or((!matches.is_empty()).then_some(0));
        self.find = Some(Find { query: query.to_string(), matches, current });
    }

    fn lines_to_find_in(&self) -> Cow<'_, [String]> {
        if self.shows_markdown_preview()
            && let Some(md) = self.markdown_doc()
        {
            return Cow::Owned(md.texts());
        }
        self.doc().map_or(Cow::Borrowed(&[]), |d| Cow::Borrowed(&d.lines))
    }

    /// Whether the find field searches as typed: a file of at most
    /// [`FIND_AS_TYPED_MAX`]; a bigger one is searched on Enter.
    pub fn finds_as_typed(&self) -> bool {
        self.doc().is_none_or(|d| d.size <= FIND_AS_TYPED_MAX)
    }

    /// Go to the next match (or the previous: `-1`), wrapping.
    pub fn next_match(&mut self, step: isize) {
        let Some(find) = self.find.as_mut() else { return };
        if find.matches.is_empty() {
            return;
        }
        let n = find.matches.len() as isize;
        let at = find.current.map_or(0, |c| c as isize);
        find.current = Some((at + step).rem_euclid(n) as usize);
        self.go_to_match();
    }

    /// Bring the current match into view.
    fn go_to_match(&mut self) {
        if self.shows_markdown_preview() {
            self.md_to_match = true;
            return;
        }
        let Some(line) = self.find.as_ref().and_then(|f| f.current.map(|c| f.matches[c].line)) else { return };
        let rows = self.rows.max(1);
        if line < self.top || line >= self.top + rows {
            self.top = line.saturating_sub(rows / 3);
        }
    }
}
