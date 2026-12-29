use super::*;
use crate::model::render::Frame;

fn frame(bytes: &[u8]) -> Frame {
    let mut s = yori_vt::Screen::new(40, 2).unwrap();
    s.feed(bytes);
    let mut f = Frame::new();
    f.update(&mut s);
    f
}

const M: Metrics = Metrics { cell: (8.0, 20.0), size: 13.0, fonts: 0 };

#[test]
fn every_glyph_sits_on_its_cell() {
    let mut fonts = Fonts::bundled();
    let f = frame(b"a\x1b[1mb\x1b[3mc\x1b[m  d");
    let row = shape(&f.rows[0], &mut fonts, M);
    let cols: Vec<u16> = row.glyphs.iter().map(|g| g.col).collect();
    assert_eq!(cols, [0, 1, 2, 5]);
    // The terminal font's own glyphs start at their cell's left edge.
    assert!(row.glyphs.iter().all(|g| g.dx.abs() < 1.0), "{:?}", row.glyphs);
    // Plain, bold and bold italic: three runs, three faces.
    assert_eq!(row.fonts.len(), 3);
}

#[test]
fn a_wide_character_takes_its_two_cells_and_fits_them() {
    let mut fonts = Fonts::bundled();
    // A fullwidth Latin letter the bundled font lacks, drawn with its box.
    let f = frame("x\u{FF21}y".as_bytes());
    let row = shape(&f.rows[0], &mut fonts, M);
    let cols: Vec<u16> = row.glyphs.iter().map(|g| g.col).collect();
    assert_eq!(cols, [0, 1, 3], "y after the two cells");
    let wide = row.glyphs[1];
    assert!(wide.dx >= 0.0 && wide.dx < 16.0);
}

#[test]
fn styles_become_lines_and_backgrounds() {
    let mut fonts = Fonts::bundled();
    let f = frame(b"\x1b[4:3;58;2;255;0;0;41mab\x1b[m\x1b[9;53mc\x1b[m\x1b[7md\x1b[m\x1b[8me\x1b[m");
    let row = shape(&f.rows[0], &mut fonts, M);
    let kinds: Vec<Line> = row.lines.iter().map(|d| d.line).collect();
    assert_eq!(kinds, [Line::Under(Underline::Curly), Line::Strike, Line::Over]);
    assert_eq!(row.lines[0].ink, Ink::Rgb(yori_vt::Rgb::new(255, 0, 0)));
    assert_eq!(row.lines[0].cols, (0, 2));
    // The red background over two cells, and the inverse cell's.
    assert_eq!(row.backgrounds.len(), 2);
    assert_eq!((row.backgrounds[0].0, row.backgrounds[0].1), (0, 2));
    assert_eq!(row.backgrounds[1], (3, 4, Ink::Fg));
    // Invisible text has no glyph.
    assert!(row.glyphs.iter().all(|g| g.col != 4));
}

#[test]
fn box_drawing_is_shapes_not_glyphs() {
    let mut fonts = Fonts::bundled();
    let f = frame("┌─┐█".as_bytes());
    let row = shape(&f.rows[0], &mut fonts, M);
    assert!(row.glyphs.is_empty());
    assert_eq!(row.shapes.len(), 4);
}

#[test]
fn predicted_cells_are_put_in_a_row_of_their_own_in_the_look_of_the_cell_before() {
    let mut fonts = Fonts::bundled();
    let f = frame(b"$ \x1b[1;32mls\x1b[m old");
    let base = f.rows[0].clone();
    let at = std::time::Instant::now();
    let cells = [
        predict::Cell { col: 4, row: 0, text: Some('x'), at },
        predict::Cell { col: 5, row: 0, text: Some('y'), at },
        predict::Cell { col: 7, row: 0, text: None, at },
    ];
    let row = predicted_row(&base, &cells);
    assert_eq!(row.plain(0, 40), "$ lsxyl");
    // `x` as the bold green `s` before it; `y` as `x`.
    assert!(row.cells[4].style.bold && row.cells[5].style.bold);
    assert_eq!(row.cells[4].fg, base.cells[3].fg);
    // The same id and version: drawn in the frame row's place.
    assert_eq!((row.id, row.version), (base.id, base.version));
    // The frame's own row is untouched.
    assert_eq!(f.rows[0].plain(0, 40), "$ ls old");
    let shaped = shape(&row, &mut fonts, M);
    let cols: Vec<u16> = shaped.glyphs.iter().map(|g| g.col).collect();
    assert_eq!(cols, [0, 2, 3, 4, 5, 6]);
}

#[test]
fn regression_a_tall_copy_gets_every_row_even_when_the_short_copy_sizes_the_tab() {
    use crate::model::layouts::{FileRead, Found, read};
    let (mut w, id) = crate::model::workspace::tests::connected_one();
    let text = r#"{"format":1,"root":{"type":"column","children":[
        {"type":"panes","id":"short","size":180},{"type":"panes","id":"tall"}
    ]}}"#;
    let file =
        FileRead { folder: None, name: "copies".into(), text: Some(text.into()), says: read(text).map(Into::into) };
    w.layouts_read(Found { names: vec![file.name.clone()], files: vec![file] });
    w.switch_layout("copies").unwrap();
    let tall = w.outside().spot("tall").unwrap().content;
    w.open_block_menu("tall".into(), tall).unwrap();
    w.new_tab_menu_pick(None).unwrap();
    let short = w.outside().spot("short").unwrap().content;
    w.focus_panes_at((short.x + 10., short.y + 10.));
    assert!(w.focused_group(&"short".into()));
    w.panes.get_mut(&id).unwrap().presence.driver = None;
    w.on_pane_event(id, yori_client::Event::Size { cols: 80, rows: 50 });
    let measured = w.win().geometry.unwrap();
    w.set_geometry(measured);
    let mut terminals = Terminals::default();
    terminals.prepare(&mut w, &mut Fonts::bundled(), M);
    let pane = &w.panes[&id];
    let rects = w.pane_rects();
    assert_eq!(rects.len(), 2);
    for (_, rect) in rects {
        let seen = pane.seen_in(id, w.win().geometry.unwrap().cells(rect));
        let top = usize::from(seen.crop().1);
        for row in pane.frame.rows.iter().skip(top).take(usize::from(seen.cells.rows)) {
            assert!(terminals.rows[&(id, 0)].peek(row).is_some());
        }
    }
}
