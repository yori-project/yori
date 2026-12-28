//! Links: text a program marks as leading somewhere (OSC 8).
//! The screen says each cell's target; this finds every cell of the link
//! through one, so the whole link is marked while the pointer is on it, however
//! the program wrapped it over rows.

use super::layout::PaneId;

mod file_path;
#[cfg(test)]
mod file_path_tests;
mod logical_line;
pub use file_path::{FileLocation, FilePathHit, file_path_at, is_file_url, parse_file_url, resolve_candidates};
pub(super) use file_path::{normalize_join, parse_fragment_loc, percent_decode};

/// A link in a pane's view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The pane it is in.
    pub pane: PaneId,
    /// Where it leads, as its program gave it.
    pub target: String,
    /// The cells it is drawn across, top to bottom.
    pub spans: Vec<Span>,
    /// Parsed file path when this link points to a local/remote file to open in Yori's editor.
    pub file_path: Option<FilePathHit>,
}

/// A link's cells on one row of the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// The row, in the view.
    pub row: u16,
    /// Its first column.
    pub from: u16,
    /// One past its last column.
    pub to: u16,
}

/// What was done with links since the app opened.
#[derive(Debug, Clone, Default)]
pub struct LinksDone {
    /// How many the app asked to open (a harness build opens none).
    pub opened: u64,
    /// The last one asked to open.
    pub last: Option<String>,
    /// The last one "Copy link" put on the clipboard.
    pub copied: Option<String>,
    /// How links open: `"system"`, `"stand-in"` or `"harness"` (counted only).
    pub opens_with: &'static str,
}

/// A view of a screen whose cells may lead somewhere.
pub trait Targets {
    /// The view's size: columns, rows.
    fn size(&self) -> (u16, u16);
    /// Where the cell `(col, row)` leads, if it is part of a link.
    fn target_at(&self, cell: (u16, u16)) -> Option<String>;
}

impl Targets for yori_vt::Screen {
    fn size(&self) -> (u16, u16) {
        yori_vt::Screen::size(self)
    }

    fn target_at(&self, (col, row): (u16, u16)) -> Option<String> {
        self.hyperlink_at(col, row)
    }
}

/// The link through the cell `at` of `pane`, whose view is `view`: every
/// cell next to it in reading order, on across the ends of rows, with the
/// same target. None when `at` is in no link. A `file://` one is a file of the
/// pane's machine when it names no host or one of `own_hosts`.
pub fn link_at(pane: PaneId, at: (u16, u16), view: &impl Targets, own_hosts: &[String]) -> Option<Link> {
    let (cols, rows) = view.size();
    let (cols, rows) = (usize::from(cols), usize::from(rows));
    if usize::from(at.0) >= cols || usize::from(at.1) >= rows {
        return None;
    }
    let target = view.target_at(at)?;
    let cell = |i: usize| ((i % cols) as u16, (i / cols) as u16);
    let same = |i: usize| view.target_at(cell(i)).as_deref() == Some(target.as_str());
    let here = usize::from(at.1) * cols + usize::from(at.0);
    let first = (0..here).rev().take_while(|&i| same(i)).last().unwrap_or(here);
    let last = (here + 1..cols * rows).take_while(|&i| same(i)).last().unwrap_or(here);
    let file_path = parse_file_url(&target, own_hosts);
    Some(Link { pane, target, spans: spans(first, last, cols), file_path })
}

/// Where plain `http://` and `https://` addresses are in `text` (as the owner
/// answered 2026-11-25): the byte range of each, the only text in a chat
/// message that is a link. One starts at the start of the text or after a space
/// or an opening bracket or quote, and runs to the next blank; what ends a
/// sentence after it (`.`, `,`, `;`, `:`, `!`, `?`, a quote, or a closing
/// bracket it didn't open) isn't part of it. One with nothing after its `//`
/// isn't a link.
pub fn web_links(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find("http").map(|at| from + at) {
        from = found + 4;
        let starts_a_word =
            text[..found].chars().next_back().is_none_or(|c| c.is_whitespace() || "([{<\"'".contains(c));
        let scheme = ["https://", "http://"].into_iter().find(|s| text[found..].starts_with(s));
        let (true, Some(scheme)) = (starts_a_word, scheme) else { continue };
        let end = text[found..].find(char::is_whitespace).map_or(text.len(), |at| found + at);
        let end = found + trimmed(&text[found..end]);
        if end > found + scheme.len() {
            out.push(found..end);
            from = end;
        }
    }
    out
}

/// How much of `word`, an address and what follows it to the next blank,
/// is the address: what ends a sentence after it left out, and a closing
/// bracket only when the address opened one.
fn trimmed(word: &str) -> usize {
    let mut end = word.len();
    while let Some(last) = word[..end].chars().next_back() {
        let unopened = |open: char| word[..end].matches(open).count() < word[..end].matches(last).count();
        let drop = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'' => true,
            ')' => unopened('('),
            ']' => unopened('['),
            '}' => unopened('{'),
            '>' => unopened('<'),
            _ => false,
        };
        if !drop {
            break;
        }
        end -= last.len_utf8();
    }
    end
}

/// The cells `first..=last`, in reading order over rows of `cols`, as one
/// span for each row they are on.
fn spans(first: usize, last: usize, cols: usize) -> Vec<Span> {
    (first / cols..=last / cols)
        .map(|row| Span {
            row: row as u16,
            from: (first.max(row * cols) - row * cols) as u16,
            to: (last.min(row * cols + cols - 1) - row * cols + 1) as u16,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A view of `size` showing `rows`, each cell's target its letter's
    /// (`a` leads to "a"), a space none.
    struct View {
        size: (u16, u16),
        rows: Vec<Vec<char>>,
    }

    impl Targets for View {
        fn size(&self) -> (u16, u16) {
            self.size
        }

        fn target_at(&self, (c, r): (u16, u16)) -> Option<String> {
            let ch = *self.rows.get(usize::from(r))?.get(usize::from(c))?;
            (ch != ' ').then(|| ch.to_string())
        }
    }

    fn view(size: (u16, u16), rows: &[&str]) -> View {
        View { size, rows: rows.iter().map(|r| r.chars().collect()).collect() }
    }

    fn span(row: u16, from: u16, to: u16) -> Span {
        Span { row, from, to }
    }

    fn found(text: &str) -> Vec<&str> {
        web_links(text).into_iter().map(|r| &text[r]).collect()
    }

    #[test]
    fn plain_http_and_https_addresses_are_links_and_nothing_else_is() {
        assert_eq!(found("see https://example.com/a?b=1#c now"), ["https://example.com/a?b=1#c"]);
        assert_eq!(found("http://host:8080/x"), ["http://host:8080/x"]);
        assert_eq!(found("two: https://a.example and http://b.example."), ["https://a.example", "http://b.example"]);
        assert!(found("ftp://x.example file:///etc/passwd mailto:me@x.example www.example.com").is_empty());
        assert!(found("nohttps://x.example https:// http:").is_empty(), "not at a word's start, or nothing after");
    }

    #[test]
    fn what_ends_a_sentence_after_an_address_is_not_part_of_it() {
        assert_eq!(found("(see https://example.com/wiki/A_(b)), then"), ["https://example.com/wiki/A_(b)"]);
        assert_eq!(found("\"https://example.com/x\"!"), ["https://example.com/x"]);
        assert_eq!(found("go to https://example.com/x.\nnext line"), ["https://example.com/x"]);
    }

    #[test]
    fn a_link_on_one_row_is_every_cell_of_it_and_no_other() {
        let link = link_at(PaneId(1), (4, 0), &view((8, 1), &[" aa aaab"]), &[]).unwrap();
        assert_eq!(link.target, "a");
        assert_eq!(link.spans, [span(0, 4, 7)]);
    }

    #[test]
    fn a_link_wrapped_over_rows_is_found_from_any_of_its_cells() {
        let rows = ["   a", "aaaa", "a   "];
        let whole = [span(0, 3, 4), span(1, 0, 4), span(2, 0, 1)];
        for at in [(3, 0), (2, 1), (0, 2)] {
            assert_eq!(link_at(PaneId(1), at, &view((4, 3), &rows), &[]).unwrap().spans, whole, "from {at:?}");
        }
    }

    #[test]
    fn a_cell_in_no_link_or_outside_the_view_has_none() {
        assert_eq!(link_at(PaneId(1), (0, 0), &view((4, 1), &[" aaa"]), &[]), None);
        assert_eq!(link_at(PaneId(1), (4, 0), &view((4, 1), &[" aaa"]), &[]), None);
        assert_eq!(link_at(PaneId(1), (1, 1), &view((4, 1), &[" aaa"]), &[]), None);
    }

    #[test]
    fn a_link_filling_the_whole_view_ends_at_its_edges() {
        let link = link_at(PaneId(1), (1, 1), &view((2, 2), &["aa", "aa"]), &[]).unwrap();
        assert_eq!(link.spans, [span(0, 0, 2), span(1, 0, 2)]);
    }
}
