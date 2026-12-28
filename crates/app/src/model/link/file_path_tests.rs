//! Unit tests for terminal file-path extraction, OSC 8 `file://` parsing,
//! and cwd + session-root candidate resolution.

use super::file_path::parse_file_token;
use super::logical_line::word_around;
use super::{Link, Span, file_path_at, parse_file_url, resolve_candidates};
use crate::model::layout::PaneId;
use crate::model::render::Frame;

#[test]
fn parses_file_tokens_with_line_column_and_range_suffixes() {
    let a = parse_file_token("src/main.rs:42:10").unwrap();
    assert_eq!((a.path.as_str(), a.at.line, a.at.end_line, a.at.column), ("src/main.rs", Some(42), None, Some(10)));

    let b = parse_file_token("crates/app/src/lib.rs:10-25").unwrap();
    assert_eq!(
        (b.path.as_str(), b.at.line, b.at.end_line, b.at.column),
        ("crates/app/src/lib.rs", Some(10), Some(25), None)
    );

    let c = parse_file_token("foo.ts(12,4)").unwrap();
    assert_eq!((c.path.as_str(), c.at.line, c.at.column), ("foo.ts", Some(12), Some(4)));

    let d = parse_file_token("\"./Cargo.toml\",").unwrap();
    assert_eq!((d.path.as_str(), d.at.line), ("./Cargo.toml", None));

    let e = parse_file_token("~/docs/notes.md:7:").unwrap();
    assert_eq!((e.path.as_str(), e.at.line), ("~/docs/notes.md", Some(7)));

    let f = parse_file_token("Makefile").unwrap();
    assert_eq!(f.path, "Makefile");
}

#[test]
fn rejects_urls_flags_and_plain_words() {
    assert!(parse_file_token("https://example.com/a.rs").is_none());
    assert!(parse_file_token("http://localhost:3000/index.html").is_none());
    assert!(parse_file_token("--manifest-path").is_none());
    assert!(parse_file_token("hello").is_none());
    assert!(parse_file_token("v1.2.3").is_none());
    assert!(parse_file_token(".").is_none());
    assert!(parse_file_token("..").is_none());
}

#[test]
fn parses_osc8_file_urls_with_percent_decoding_and_fragments() {
    let a = parse_file_url("file:///Users/dev/project/src/lib.rs#L12-L20", &[]).unwrap();
    assert_eq!((a.path.as_str(), a.at.line, a.at.end_line), ("/Users/dev/project/src/lib.rs", Some(12), Some(20)));

    let b = parse_file_url("file://localhost/tmp/my%20file.rs#L5C9", &[]).unwrap();
    assert_eq!((b.path.as_str(), b.at.line, b.at.column), ("/tmp/my file.rs", Some(5), Some(9)));

    assert!(parse_file_url("https://example.com/a.rs", &[]).is_none());
}

#[test]
fn resolves_candidates_against_cwd_then_session_root() {
    assert_eq!(resolve_candidates("/etc/hosts", Some("/repo"), Some("/root")), vec!["/etc/hosts"]);
    assert_eq!(resolve_candidates("~/notes.md", Some("/repo"), None), vec!["notes.md"]);
    assert_eq!(
        resolve_candidates("../shared/lib.rs", Some("/repo/sub"), Some("/repo")),
        vec!["/repo/shared/lib.rs", "/shared/lib.rs"]
    );
    assert_eq!(
        resolve_candidates("src/main.rs", Some("/repo/sub"), Some("/repo")),
        vec!["/repo/sub/src/main.rs", "/repo/src/main.rs"]
    );
}

#[test]
fn a_file_url_is_only_a_file_of_the_terminals_own_machine() {
    let own = ["Studio".to_string()];
    let path = |url: &str| parse_file_url(url, &own).map(|hit| hit.path);
    for host in ["", "localhost", "LOCALHOST", "studio", "studio.lan"] {
        assert_eq!(path(&format!("file://{host}/a/b.rs")).as_deref(), Some("/a/b.rs"), "{host:?}");
    }
    for host in ["build", "studio2", "studio@build", "127.0.0.1"] {
        assert_eq!(path(&format!("file://{host}/a/b.rs")), None, "{host:?}");
    }
    assert_eq!(path("file://studio"), None, "no path");
    assert_eq!(path("FILE:///a/b.rs").as_deref(), Some("/a/b.rs"), "the scheme in any case");
}

#[test]
fn a_word_after_a_wide_blank_starts_at_a_character() {
    for blank in ['\u{3000}', '\u{a0}', '\u{2003}', ' '] {
        let text = format!("見る{blank}src/main.rs{blank}です");
        let at = text.find("main").unwrap();
        assert_eq!(&text[word_around(&text, at).unwrap()], "src/main.rs", "{blank:?}");
        assert_eq!(word_around(&text, text.find(blank).unwrap()), None, "{blank:?}");
    }
}

/// The path at `at` of a view of `size` once a program wrote `output`.
fn path_at(size: (u16, u16), output: &str, at: (u16, u16)) -> Option<Link> {
    let mut screen = yori_vt::Screen::new(size.0, size.1).unwrap();
    screen.feed(output.as_bytes());
    let mut frame = Frame::new();
    frame.update(&mut screen);
    file_path_at(PaneId(1), at, &frame.rows)
}

#[test]
fn a_path_after_wide_characters_is_marked_in_the_cells_it_is_drawn_in() {
    // Three wide characters and a wide blank: eight columns before the path.
    let output = "日本語\u{3000}src/main.rs:7";
    let link = path_at((40, 3), output, (8, 0)).unwrap();
    assert_eq!(link.target, "src/main.rs:7");
    assert_eq!(link.spans, [Span { row: 0, from: 8, to: 21 }]);
    assert_eq!(path_at((40, 3), output, (20, 0)).unwrap().spans, link.spans, "from its last cell");
    assert_eq!(path_at((40, 3), output, (7, 0)), None, "the blank's second half");
    assert_eq!(path_at((40, 3), output, (21, 0)), None, "past its end");
}

#[test]
fn a_wide_name_is_marked_whole_from_either_half_of_a_character() {
    let whole = [Span { row: 0, from: 2, to: 13 }];
    for col in [2, 8, 9, 12] {
        assert_eq!(path_at((40, 3), "> src/日本.rs", (col, 0)).unwrap().spans, whole, "from {col}");
    }
}

#[test]
fn a_path_is_joined_only_over_rows_the_terminal_wrapped() {
    let wrapped = path_at((10, 4), "at crates/app/x.rs", (1, 1)).unwrap();
    assert_eq!(wrapped.target, "crates/app/x.rs");
    assert_eq!(wrapped.spans, [Span { row: 0, from: 3, to: 10 }, Span { row: 1, from: 0, to: 8 }]);
    // The first line fills its row, but its program ended it.
    let ended = path_at((10, 4), "src/ab1.rs\r\nsrc/cd2.rs", (1, 1)).unwrap();
    assert_eq!(ended.target, "src/cd2.rs");
    // A wrapped row's last cell may be blank.
    assert_eq!(path_at((10, 4), "at a/bcd  src/cd2.rs", (1, 1)).unwrap().target, "src/cd2.rs");
}

#[test]
fn the_path_pointed_at_in_the_scrollback_is_the_one_drawn_there() {
    let mut screen = yori_vt::Screen::new(20, 2).unwrap();
    screen.feed(b"src/one.rs\r\nsrc/two.rs\r\nsrc/three.rs\r\nsrc/four.rs");
    screen.scroll_viewport(yori_vt::Scroll::Top);
    let mut frame = Frame::new();
    frame.update(&mut screen);
    assert_eq!(file_path_at(PaneId(1), (0, 0), &frame.rows).unwrap().target, "src/one.rs");
}
