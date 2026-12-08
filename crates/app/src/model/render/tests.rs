//! The pane render state's tests: frames and the row cache.

use super::*;

fn screen(cols: u16, rows: u16) -> Screen {
    let mut s = Screen::new(cols, rows).unwrap();
    s.set_render_holds(true).unwrap();
    s
}

/// Shape every row of `frame` through `cache`; how many were shaped.
fn shape_all(frame: &Frame, cache: &mut RowCache<String>) -> u64 {
    let before = cache.shaped;
    for row in &frame.rows {
        cache.get(row, |r| r.plain(0, usize::MAX));
    }
    cache.retain(&frame.rows);
    cache.shaped - before
}

#[test]
fn the_first_frame_shapes_every_row_and_an_idle_one_none() {
    let mut s = screen(20, 4);
    let mut f = Frame::new();
    let mut cache = RowCache::default();
    s.feed(b"one\r\ntwo");
    assert!(f.update(&mut s));
    assert_eq!(f.size, (20, 4));
    assert_eq!(shape_all(&f, &mut cache), 4);
    assert_eq!(f.rows[1].plain(0, 20), "two");
    // Nothing changed: nothing to draw, nothing shaped.
    assert!(!f.update(&mut s));
    assert_eq!(shape_all(&f, &mut cache), 0);
}

#[test]
fn a_selection_is_drawn_without_shaping_its_rows_again() {
    let mut s = screen(20, 4);
    let mut f = Frame::new();
    let mut cache = RowCache::default();
    s.feed(b"one two\r\nthree");
    f.update(&mut s);
    shape_all(&f, &mut cache);
    s.select((4, 0), (2, 1), false).unwrap();
    assert!(f.update(&mut s), "a new selection is something to draw");
    assert_eq!(f.rows[0].selection, Some((4, 19)));
    assert_eq!(f.rows[1].selection, Some((0, 2)));
    assert_eq!(f.rows[2].selection, None);
    assert_eq!(shape_all(&f, &mut cache), 0, "no row shaped again");
    assert_eq!(s.selection_text().as_deref(), Some("two\nthr"));
    s.clear_selection();
    f.update(&mut s);
    assert!(f.rows.iter().all(|r| r.selection.is_none()));
}

#[test]
fn only_rows_whose_cells_changed_are_shaped_again() {
    let mut s = screen(20, 4);
    let mut f = Frame::new();
    let mut cache = RowCache::default();
    s.feed(b"top\r\nmiddle\r\nstatus: 1");
    f.update(&mut s);
    shape_all(&f, &mut cache);
    // A status row rewritten in place: that row only.
    s.feed(b"\x1b7\x1b[3;1H\x1b[2Kstatus: 2\x1b8");
    assert!(f.update(&mut s));
    assert_eq!(f.changed_rows, 1, "{} dirty", f.dirty_rows);
    assert_eq!(shape_all(&f, &mut cache), 1);
    assert_eq!(f.rows[2].plain(0, 20), "status: 2");
}

#[test]
fn a_scroll_shapes_only_the_new_rows_though_every_row_is_marked_dirty() {
    let mut s = screen(20, 4);
    let mut f = Frame::new();
    let mut cache = RowCache::default();
    s.feed(b"a\r\nb\r\nc\r\nd");
    f.update(&mut s);
    shape_all(&f, &mut cache);
    s.feed(b"\r\ne");
    assert!(f.update(&mut s));
    assert_eq!(f.dirty_rows, 4, "libghostty-vt marks every row after a scroll");
    // The rows that moved keep their ids and cells: only the new last
    // row (and the one the cursor left, at most) are shaped again.
    let shaped = shape_all(&f, &mut cache);
    assert!(shaped <= 2, "shaped {shaped}");
    let text: Vec<String> = f.rows.iter().map(|r| r.plain(0, 20)).collect();
    assert_eq!(text, ["b", "c", "d", "e"]);
    assert_eq!(cache.len(), 4, "the cache keeps only rows on screen");
}

#[test]
fn styles_and_colours_reach_the_cells() {
    let mut s = screen(20, 2);
    let mut f = Frame::new();
    s.feed(b"\x1b[1;3;4:3;38;2;1;2;3;48;5;1mX\x1b[m\x1b[9;53;7mY\x1b[m\xe6\x97\xa5");
    f.update(&mut s);
    let row = &f.rows[0];
    let x = row.cells[0];
    assert!(x.style.bold && x.style.italic);
    assert_eq!(x.style.underline, yori_vt::Underline::Curly);
    assert_eq!(x.fg, Some(Rgb::new(1, 2, 3)));
    assert!(x.bg.is_some(), "palette colour 1, resolved");
    let y = row.cells[1];
    assert!(y.style.strikethrough && y.style.overline && y.style.inverse);
    assert_eq!(row.cells[2].width, Width::Wide);
    assert_eq!(row.cell_text(&row.cells[2]), "日");
    assert_eq!(row.cells[3].width, Width::SpacerTail);
    assert_eq!(row.plain(0, 20), "XY日");
}

#[test]
fn a_held_frame_stays_until_the_hold_ends() {
    let mut s = screen(20, 2);
    let mut f = Frame::new();
    s.feed(b"before");
    f.update(&mut s);
    s.feed(b"\x1b[?2026h\r\x1b[2Kpartial");
    f.update(&mut s);
    assert!(f.held);
    assert_eq!(f.rows[0].plain(0, 20), "before", "no torn frame while held");
    s.feed(b" and complete\x1b[?2026l");
    f.update(&mut s);
    assert!(!f.held);
    assert_eq!(f.rows[0].plain(0, 20), "partial and complete");
}

#[test]
fn a_change_of_colours_alone_is_a_change_drawn() {
    let mut s = screen(10, 2);
    s.set_default_colors(&yori_vt::DefaultColors {
        foreground: Some(Rgb::new(0xC9, 0xCE, 0xD6)),
        background: Some(Rgb::new(0x11, 0x14, 0x19)),
        ..Default::default()
    })
    .unwrap();
    let mut f = Frame::new();
    let mut cache = RowCache::default();
    s.feed(b"x");
    f.update(&mut s);
    shape_all(&f, &mut cache);
    // OSC 11 (background) and 12 (cursor): no row is dirty, yet the look changed.
    s.feed(b"\x1b]11;#402020\x07");
    assert!(f.update(&mut s), "a new background is drawn");
    assert_eq!(f.colors.background, Rgb::new(0x40, 0x20, 0x20));
    assert_eq!(shape_all(&f, &mut cache), 0, "and nothing is shaped for it");
    s.feed(b"\x1b]12;#00ff00\x07");
    assert!(f.update(&mut s), "a new cursor colour is drawn");
    assert_eq!(f.colors.cursor, Some(Rgb::new(0, 0xff, 0)));
    assert!(!f.update(&mut s), "and then nothing more");
}

#[test]
fn a_new_screen_draws_in_full() {
    let mut s = screen(10, 2);
    let mut f = Frame::new();
    let mut cache = RowCache::default();
    s.feed(b"old");
    f.update(&mut s);
    shape_all(&f, &mut cache);
    let mut s = screen(10, 2);
    s.feed(b"new");
    assert!(f.update(&mut s));
    assert_eq!(f.rows[0].plain(0, 10), "new");
    assert!(shape_all(&f, &mut cache) >= 1);
}

#[test]
fn a_bigger_screen_is_cropped_following_the_cursor_and_a_smaller_one_from_the_top_left() {
    assert_eq!(crop((80, 24), (80, 24), (79, 23)), (0, 0));
    assert_eq!(crop((20, 4), (10, 2), (14, 3)), (5, 2));
    assert_eq!(crop((20, 4), (10, 2), (0, 0)), (0, 0));
    assert_eq!(crop((20, 4), (10, 2), (19, 3)), (10, 2));
    assert_eq!(crop((10, 2), (40, 20), (5, 1)), (0, 0));
}
