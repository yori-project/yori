//! The file viewer's tests.

use super::*;
use crate::language::Said;
use yori_client::find::MAX_MATCHES;

/// What the bar says of `doc`.
fn notes(doc: &Doc) -> Vec<String> {
    doc.notes().iter().map(Said::in_english).collect()
}

#[test]
fn a_nul_in_the_first_8_kib_is_binary_and_nothing_is_drawn() {
    let doc = prepare(Path::new("logo.bin"), &[0, 159, 146, 150, 0, 1, 2], 2_300_000, false, &Default::default());
    assert!(doc.binary && doc.lines.is_empty());
    assert_eq!(notes(&doc), ["binary file, 2.3 MB: not shown"]);
    // Past the probe, a NUL is a control character, escaped.
    let mut late = vec![b'a'; BINARY_PROBE + 1];
    late.push(0);
    let doc = prepare(Path::new("x.txt"), &late, late.len() as u64, false, &Default::default());
    assert!(!doc.binary);
    assert!(doc.lines[0].ends_with("\\x00"));
}

#[test]
fn a_big_file_is_cut_and_said_so_and_past_1_mib_is_plain() {
    let bytes = "fn x() {}\n".repeat(1000);
    let doc = prepare(Path::new("big.rs"), bytes.as_bytes(), 40_000_000, true, &Default::default());
    assert!(doc.cut && !doc.highlighted());
    assert_eq!(notes(&doc), ["cut: the file is 40.0 MB", "not highlighted: over 1 MiB"]);
    assert_eq!(Said::from(size_words(812)).in_english(), "812 bytes");
    assert_eq!(Said::from(size_words(9_437_184)).in_english(), "9.4 MB");
    assert_eq!(Said::from(size_words(12_340_000)).in_english(), "12.3 MB");
}

#[test]
fn encodings_are_read_as_q31_says() {
    assert_eq!(decode(b"\xEF\xBB\xBFhi"), ("hi".into(), Encoding::Utf8));
    assert_eq!(decode(b"\xFF\xFEh\0i\0"), ("hi".into(), Encoding::Utf16Le));
    assert_eq!(decode(b"\xFE\xFF\0h\0i"), ("hi".into(), Encoding::Utf16Be));
    // Latin-1: not valid UTF-8, each bad byte U+FFFD, and the bar says so.
    let (text, enc) = decode(b"caf\xE9");
    assert_eq!((text.as_str(), enc), ("caf\u{FFFD}", Encoding::NotUtf8));
    let doc = prepare(Path::new("latin1.txt"), b"caf\xE9\n", 5, false, &Default::default());
    assert_eq!(notes(&doc), ["not valid UTF-8"]);
    // UTF-16 with its byte-order mark isn't binary for its NULs.
    let doc = prepare(Path::new("u16.txt"), b"\xFF\xFEo\0k\0\n\0", 8, false, &Default::default());
    assert!(!doc.binary);
    assert_eq!(doc.lines, ["ok"]);
}

#[test]
fn control_characters_are_escaped_tabs_are_spaces_and_long_lines_are_cut() {
    let (lines, long) = shown_lines("a\tb\r\n\x1b[31mred\x7f\n");
    assert_eq!(lines, ["a   b", "\\x1b[31mred\\x7f"]);
    assert_eq!(long, 0);
    let (lines, long) = shown_lines(&"x".repeat(20_000));
    assert_eq!((lines[0].chars().count(), long), (MAX_LINE_CHARS + 1, 1));
    assert!(lines[0].ends_with('…'));
    assert_eq!(shown_lines("").0, [""]);
    assert_eq!(shown_lines("one\n").0, ["one"]);
}

#[test]
fn a_read_with_the_same_stamp_isnt_redrawn_and_find_goes_to_each_match() {
    let id = MachineId::new("build");
    let mut v = Viewer::new(id, "src/main.rs".into(), None);
    let doc = prepare(Path::new("main.rs"), b"one\ntwo One\nthree\n", 18, false, &Default::default());
    let stamp = test_stamp(1);
    assert!(v.take_read("/h/src/main.rs".into(), stamp, doc.clone()));
    assert!(!v.take_read("/h/src/main.rs".into(), stamp, doc.clone()), "unchanged");
    assert!(v.take_read("/h/src/main.rs".into(), test_stamp(2), doc));
    v.rows = 2;
    v.search("one");
    let find = v.find.clone().unwrap();
    let found: Vec<_> = find.matches.iter().map(|m| (m.line, m.start, m.end)).collect();
    assert_eq!(found, [(0, 0, 3), (1, 4, 7)]);
    v.next_match(1);
    assert_eq!(v.find.as_ref().unwrap().current, Some(1));
    v.next_match(1);
    assert_eq!(v.find.as_ref().unwrap().current, Some(0), "wraps");
    v.selection = Some(Selection { from: (1, 4), to: (0, 1) });
    assert_eq!(v.selection_text().as_deref(), Some("ne\ntwo "));
    assert_eq!(v.rows_in_view(), ["one", "two One"]);
    v.scroll(5);
    assert_eq!(v.top, 1, "never past the last screenful");
}

#[test]
fn find_stops_at_its_cap_across_lines_and_finds_a_lines_matches_by_halving() {
    let id = MachineId::new("build");
    let mut v = Viewer::new(id.clone(), "many.txt".into(), None);
    // 2,000 lines of 100 matches each: 200,000, cut at the cap.
    let text = format!("{}\n", "a".repeat(100)).repeat(2_000);
    let doc = prepare(Path::new("many.txt"), text.as_bytes(), text.len() as u64, false, &Default::default());
    v.take_read("/h/many.txt".into(), test_stamp(1), doc);
    v.search("a");
    let find = v.find.clone().unwrap();
    assert_eq!(find.matches.len(), MAX_MATCHES, "the cap holds over every line, not just one");
    assert_eq!(find.matches.last().unwrap().line, MAX_MATCHES / 100 - 1);
    assert_eq!(find.on_line(3), 300..400);
    assert_eq!(find.on_line(5_000), MAX_MATCHES..MAX_MATCHES);
    assert!(find.matches[find.on_line(7)].iter().all(|m| m.line == 7));
    assert!(v.finds_as_typed());
    // A file bigger than the as-typed bound is searched on Enter.
    let mut big = Viewer::new(id, "big.txt".into(), None);
    let doc = prepare(Path::new("big.txt"), b"x\n", FIND_AS_TYPED_MAX + 1, false, &Default::default());
    big.take_read("/h/big.txt".into(), test_stamp(1), doc);
    assert!(!big.finds_as_typed());
}

fn test_stamp(n: u64) -> Stamp {
    yori_client::files::test_stamp(n)
}
