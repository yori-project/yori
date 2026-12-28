//! Where a link in a Markdown preview leads. A document is anyone's: only a
//! web page or a mail address is handed to the system, a file is opened in a
//! viewer, and nothing else is opened at all.

use crate::model::link::{normalize_join, parse_fragment_loc, percent_decode};

/// Where a link leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// A web page or a mail address, for the system to open.
    Outside(String),
    /// A file of the document's machine, for a viewer.
    File {
        /// Its path: absolute, or from home as the document's is.
        path: String,
        /// The lines it is opened at, from 1: the first, and the last of a range.
        lines: Option<(u32, Option<u32>)>,
    },
    /// A part of the document itself.
    Section,
    /// Somewhere a preview opens nothing: another scheme, or another host.
    Refused,
}

/// Where `href` leads from the document at `document`.
pub fn link_target(href: &str, document: &str) -> LinkTarget {
    if let Some(scheme) = scheme_of(href) {
        let opens = ["http", "https", "mailto"].iter().any(|s| scheme.eq_ignore_ascii_case(s));
        return if opens { LinkTarget::Outside(href.to_string()) } else { LinkTarget::Refused };
    }
    if href.starts_with("//") || href.contains('\\') || href.chars().any(char::is_control) {
        return LinkTarget::Refused;
    }
    let (path, fragment) = href.split_once('#').unwrap_or((href, ""));
    let path = percent_decode(path.split('?').next().unwrap_or(path));
    if path.is_empty() {
        return LinkTarget::Section;
    }
    let lines = parse_fragment_loc(fragment).and_then(|at| at.line.map(|first| (first, at.end_line)));
    let folder = document.rsplit_once('/').map_or("", |(folder, _)| folder);
    // A file straight under the root has "" for its folder, as one in home has.
    let base = if document.starts_with('/') && folder.is_empty() { "/" } else { folder };
    let path = if path.starts_with('/') { normalize_join("/", &path) } else { normalize_join(base, &path) };
    LinkTarget::File { path, lines }
}

/// The scheme `href` begins with (`https` of `https://example.com`), if any.
fn scheme_of(href: &str) -> Option<&str> {
    let (scheme, _) = href.split_once(':')?;
    let named = scheme.starts_with(|c: char| c.is_ascii_alphabetic());
    (named && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))).then_some(scheme)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "/home/ana/site/docs/guide.md";

    fn file(path: &str) -> LinkTarget {
        LinkTarget::File { path: path.to_string(), lines: None }
    }

    #[test]
    fn only_web_and_mail_links_go_to_the_system() {
        for href in ["http://example.com", "HTTPS://example.com/a#b", "mailto:ana@example.com"] {
            assert_eq!(link_target(href, DOC), LinkTarget::Outside(href.to_string()));
        }
        for href in [
            "file:///etc/passwd",
            "smb://host/share",
            "javascript:alert(1)",
            "x-custom+app:do",
            "C:\\run.exe",
            "//host/share/x.md",
            "\\\\host\\share",
        ] {
            assert_eq!(link_target(href, DOC), LinkTarget::Refused, "{href}");
        }
    }

    #[test]
    fn a_relative_link_is_from_the_documents_folder() {
        assert_eq!(link_target("setup.md", DOC), file("/home/ana/site/docs/setup.md"));
        assert_eq!(link_target("../a%20b/./c.svg?raw=1#top", DOC), file("/home/ana/site/a b/c.svg"));
        assert_eq!(link_target("/etc/../srv/x.md", DOC), file("/srv/x.md"));
        assert_eq!(link_target("b.md", "a.md"), file("b.md"));
        assert_eq!(link_target("b.md", "/a.md"), file("/b.md"));
    }

    #[test]
    fn a_fragment_names_lines_or_a_part_of_the_document() {
        let at = LinkTarget::File { path: "/home/ana/site/docs/x.rs".into(), lines: Some((4, Some(9))) };
        assert_eq!(link_target("x.rs#L4-L9", DOC), at);
        assert_eq!(link_target("#install", DOC), LinkTarget::Section);
    }
}
