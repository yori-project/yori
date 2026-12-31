//! Files nobody meant well by: each ends at once, in a mistake or a layout
//! within the bounds.

use super::*;
use crate::model::blocks::{Spot, arrange};
use crate::model::layout::Rect;

#[test]
fn nesting_is_refused_at_its_bound_and_costs_nothing_past_it() {
    let nested = |levels: usize| {
        let open = r#"{ "type": "row", "children": ["#.repeat(levels - 1);
        file(&format!("{open}{{ \"type\": \"panes\" }}{}", "] }".repeat(levels - 1)))
    };
    assert!(read(&nested(MAX_DEPTH)).is_ok());
    let layout = read(&nested(MAX_DEPTH)).unwrap();
    let costs = crate::model::counted::costs_of(|| assert_placed_in_bounds(&layout));
    assert!((1..=2 * MAX_DEPTH).contains(&costs.measured));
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

/// A small generator of numbers, the same each time.
fn random() -> impl FnMut() -> u64 {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    }
}

#[test]
fn random_bytes_and_a_mangled_layout_never_panic() {
    let mut next = random();
    for _ in 0..2000 {
        let noise: Vec<u8> = (0..next() % 60).map(|_| next() as u8).collect();
        let _ = read(&String::from_utf8_lossy(&noise));
        let mut text: Vec<u8> = YORIS_FILE.bytes().collect();
        for _ in 0..1 + next() % 3 {
            let at = next() as usize % text.len();
            text[at] = b"{}[]\",:0eabc-. "[next() as usize % 15];
        }
        if let Ok(layout) = read(&String::from_utf8_lossy(&text)) {
            assert_placed_in_bounds(&layout);
        }
    }
}

/// Each place of `layout` is a finite one no larger than what a file may ask
/// for, and its slot is in the window but for a float larger than that.
#[track_caller]
fn assert_placed_in_bounds(layout: &Layout) {
    const WINDOW: Rect = Rect::new(0.0, 0.0, 1200.0, 800.0);
    let places = arrange(&layout.tree(&LookNumbers::default()), (WINDOW.w, WINDOW.h), &Default::default());
    for place in &places.drawn {
        let Some(Spot { slot, content, .. }) = place.spot else { continue };
        for r in [slot, content] {
            assert!([r.x, r.y, r.w, r.h].iter().all(|n| n.is_finite()) && r.w >= 0.0 && r.h >= 0.0, "{place:?}");
        }
        let is_in =
            slot.x >= 0.0 && slot.y >= 0.0 && slot.right() <= WINDOW.w + 0.01 && slot.bottom() <= WINDOW.h + 0.01;
        assert!(is_in || place.layer > 0, "{place:?}");
    }
}

#[test]
fn a_number_too_small_to_keep_is_refused_as_the_0_it_would_be() {
    for root in [
        r#"{ "type": "row", "children": [{ "type": "panes", "min": 0, "size": { "rest": 1e-50 } }, { "type": "files" }] }"#,
        r#"{ "type": "column", "children": [{ "type": "files", "size": { "content": 1e-50 } }, { "type": "panes" }] }"#,
        r#"{ "type": "panes", "floats": [{ "type": "files", "width": 1e-50, "height": 9 }] }"#,
        r#"{ "type": "panes", "floats": [{ "type": "files", "width": { "share": 1e-50 }, "height": 9 }] }"#,
    ] {
        assert_eq!(mistake(root).wrong.kind, "wrong-value", "{root}");
    }
}

#[test]
fn the_least_weight_there_is_shares_the_room() {
    let children = r#"{ "type": "panes", "min": 0, "size": { "rest": 1e-44 } }, { "type": "files", "min": 0 }"#;
    let layout = read(&file(&format!(r#"{{ "type": "row", "children": [{children}] }}"#))).unwrap();
    assert_placed_in_bounds(&layout);
}

#[test]
fn numbers_of_every_size_give_places_in_bounds() {
    const ROOT: &str = r#"{ "type": "row", "children": [
        { "type": "panes", "min": #, "size": { "rest": # } },
        { "type": "files", "gap": #, "size": { "rest": # }, "min": #, "max": # },
        { "type": "column", "size": #, "padding": #, "children": [
            { "type": "machines", "size": { "content": # } }, { "type": "agents", "min": { "inside": # } }
        ], "floats": [{ "type": "account", "at": "right", "width": { "share": # }, "height": #, "x": #, "y": # }] }
    ] }"#;
    const NUMBERS: &[&str] = &["0", "1e-50", "1e-44", "1e-3", "0.5", "1", "7", "300", "1000", "10000"];
    let mut next = random();
    let mut read_through = 0;
    for _ in 0..4000 {
        let number = |_| NUMBERS[next() as usize % NUMBERS.len()];
        let numbers: Vec<&str> = (0..ROOT.matches('#').count()).map(number).collect();
        let mut root = String::new();
        for (part, number) in ROOT.split('#').zip(numbers.iter().chain([&""])) {
            root.extend([part, number]);
        }
        if let Ok(layout) = read(&file(&root)) {
            assert_placed_in_bounds(&layout);
            read_through += 1;
        }
    }
    assert!(read_through > 100, "{read_through} were layouts");
}
