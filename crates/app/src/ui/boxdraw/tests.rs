use super::*;
use crate::ui::scene::Item;

fn rects(c: char) -> Vec<Rect> {
    let mut s = Scene::default();
    assert!(draw(&mut s, c, Rect::new(16.0, 40.0, 8.0, 20.0), Rgba::rgb(255, 255, 255)));
    s.items
        .iter()
        .filter_map(|i| match i {
            Item::Rect { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn lines_reach_the_cells_edges_so_neighbours_join() {
    // ─ spans the cell's width; │ its height, whatever the line height.
    let h = rects('─');
    assert_eq!(h.len(), 2);
    assert_eq!(h.iter().map(|r| r.x).fold(f32::MAX, f32::min), 16.0);
    assert_eq!(h.iter().map(|r| r.right()).fold(f32::MIN, f32::max), 24.0);
    let v = rects('│');
    assert_eq!(v.iter().map(|r| r.y).fold(f32::MAX, f32::min), 40.0);
    assert_eq!(v.iter().map(|r| r.bottom()).fold(f32::MIN, f32::max), 60.0);
    // Both on the same centre lines as a corner's arms.
    let corner = rects('┌');
    assert!(corner.iter().any(|r| r.x == v[0].x && r.bottom() == 60.0));
    assert!(corner.iter().any(|r| r.y == h[0].y && r.right() == 24.0));
}

#[test]
fn every_box_block_and_braille_character_draws_something() {
    for u in (0x2500..=0x259F).chain(0x2800..=0x28FF).chain(0xE0B0..=0xE0B3) {
        let c = char::from_u32(u).unwrap();
        let mut s = Scene::default();
        assert!(draws(c));
        assert!(draw(&mut s, c, Rect::new(0.0, 0.0, 8.0, 20.0), Rgba::rgb(1, 1, 1)));
        assert!(u == 0x2800 || !s.items.is_empty(), "U+{u:04X} drew nothing");
    }
    assert!(!draws('a'));
}

#[test]
fn a_double_corner_closes_without_overshooting() {
    // ╔ in a cell centred on (20, 50): the outer strokes meet at
    // (19, 49), the inner ones at (21, 51), and nothing goes further.
    let r = rects('╔');
    assert_eq!(r.len(), 4);
    assert_eq!(r.iter().map(|r| r.x).fold(f32::MAX, f32::min), 19.0);
    assert_eq!(r.iter().map(|r| r.y).fold(f32::MAX, f32::min), 49.0);
    assert!(r.contains(&Rect::new(19.0, 49.0, 5.0, 1.0)), "{r:?}");
    assert!(r.contains(&Rect::new(21.0, 51.0, 3.0, 1.0)), "{r:?}");
    assert!(r.contains(&Rect::new(19.0, 49.0, 1.0, 11.0)), "{r:?}");
    assert!(r.contains(&Rect::new(21.0, 51.0, 1.0, 9.0)), "{r:?}");
}

#[test]
fn a_full_block_fills_its_cell_exactly() {
    assert_eq!(rects('█'), vec![Rect::new(16.0, 40.0, 8.0, 20.0)]);
}
