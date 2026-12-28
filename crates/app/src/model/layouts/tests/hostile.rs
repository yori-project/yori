//! Files nobody meant well by: each ends at once, in a mistake or a layout
//! within the bounds.

use super::*;

#[test]
fn nesting_is_refused_at_its_bound_and_costs_nothing_past_it() {
    let nested = |levels: usize| {
        let open = r#"{ "type": "row", "children": ["#.repeat(levels - 1);
        file(&format!("{open}{{ \"type\": \"panes\" }}{}", "] }".repeat(levels - 1)))
    };
    assert!(read(&nested(MAX_DEPTH)).is_ok());
    assert_eq!(read(&nested(MAX_DEPTH + 1)).unwrap_err().wrong.kind, "too-deep");
    assert_eq!(read(&nested(50_000)).unwrap_err().wrong.kind, "too-deep");
    assert_eq!(read(&"[".repeat(100_000)).unwrap_err().wrong.kind, "not-json");
    assert_eq!(mistake(&format!("{}{}", "[".repeat(100_000), "]".repeat(100_000))).wrong.kind, "not-an-object");
}

#[test]
fn a_thousand_blocks_are_read_and_one_more_is_not() {
    let blocks = |n: usize| {
        let children = vec![r#"{ "type": "empty" }"#; n - 1].join(",");
        file(&format!(r#"{{ "type": "row", "children": [{children}] }}"#))
    };
    assert!(read(&blocks(MAX_NODES)).is_ok());
    assert_eq!(read(&blocks(MAX_NODES + 1)).unwrap_err().wrong.kind, "too-many-blocks");
    let floats = vec![r#"{ "type": "empty", "width": 1, "height": 1 }"#; MAX_NODES].join(",");
    let floating = file(&format!(r#"{{ "type": "panes", "floats": [{floats}] }}"#));
    assert_eq!(read(&floating).unwrap_err().wrong.kind, "too-many-blocks", "floats count too");
}

#[test]
fn a_thousand_unknown_fields_are_five_notices_and_a_count() {
    let fields: String = (0..1000).map(|n| format!(r#", "x{n}": [[{{}}]]"#)).collect();
    let layout = read(&file(&format!(r#"{{ "type": "panes"{fields} }}"#))).unwrap();
    assert_eq!((layout.notices.len(), layout.more_notices), (5, 995));
}

#[test]
fn a_strangers_words_are_cut_and_what_cant_be_seen_is_spelled_out() {
    let word = format!("```\\n\\u202e{}", "a".repeat(10_000));
    let mistake = mistake(&format!(r#"{{ "type": "panes", "id": "{word}" }}"#));
    let said = crate::language::Languages::default().show(&mistake.wrong.says.into()).text().to_string();
    assert!(said.chars().count() < 200, "{said}");
    assert!(!said.chars().any(is_unseen), "{said}");
    assert_eq!(shown_word("a\n\u{202e}b"), "a\\u{a}\\u{202e}b");
}

#[test]
fn random_bytes_and_a_mangled_layout_never_panic() {
    // A small generator of its own, the same bytes each time.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..2000 {
        let noise: Vec<u8> = (0..next() % 60).map(|_| next() as u8).collect();
        let _ = read(&String::from_utf8_lossy(&noise));
        let mut text: Vec<u8> = YORIS_FILE.bytes().collect();
        for _ in 0..1 + next() % 3 {
            let at = next() as usize % text.len();
            text[at] = b"{}[]\",:0eabc-. "[next() as usize % 15];
        }
        if let Ok(layout) = read(&String::from_utf8_lossy(&text)) {
            let tree = layout.tree(&LookNumbers::default());
            crate::model::blocks::arrange(&tree, (1200.0, 800.0), &Default::default());
        }
    }
}
