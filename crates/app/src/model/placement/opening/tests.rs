use super::*;

const AREA: Rect = Rect::new(10.0, 10.0, 100.0, 80.0);

fn free(over: &[Rect]) -> bool {
    has_opening(AREA, over, (30.0, 20.0))
}

#[test]
fn a_piece_large_enough_is_found_wherever_it_is() {
    assert!(free(&[]));
    assert!(!has_opening(AREA, &[], (101.0, 1.0)) && !has_opening(AREA, &[], (1.0, 81.0)));
    let whole = Rect::new(0.0, 0.0, 200.0, 200.0);
    assert!(!free(&[whole]));
    for hole in
        [Rect::new(10.0, 10.0, 30.0, 20.0), Rect::new(80.0, 70.0, 30.0, 20.0), Rect::new(40.0, 40.0, 30.0, 20.0)]
    {
        let round = |hole: Rect| {
            [
                Rect { h: hole.y, ..whole },
                Rect { y: hole.bottom(), ..whole },
                Rect { w: hole.x, ..whole },
                Rect { x: hole.right(), ..whole },
            ]
        };
        assert!(free(&round(hole)), "{hole:?}");
        assert!(!free(&round(Rect { w: 29.0, ..hole })) && !free(&round(Rect { h: 19.0, ..hole })), "{hole:?}");
    }
}

#[test]
fn slivers_between_what_is_over_it_are_no_piece() {
    let bars: Vec<Rect> = (0..5).map(|n| Rect::new(10.0 + 20.0 * n as f32, 0.0, 15.0, 200.0)).collect();
    assert!(!free(&bars));
    assert!(free(&bars[..3]));
}

/// `n` rectangles in and round [`AREA`], the same for the same `seed`.
fn scattered(n: usize, seed: u32) -> Vec<Rect> {
    let mut last = seed;
    let mut next = |most: u32| {
        last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((last >> 16) % most) as f32
    };
    (0..n).map(|_| Rect::new(next(110), next(90), 5.0 + next(40), 5.0 + next(40))).collect()
}

#[test]
fn among_many_it_finds_what_trying_every_place_finds() {
    let mut found = [0, 0];
    for seed in 0..200 {
        let over = scattered(8 + seed as usize % 16, seed);
        let is_free = |x: f32, y: f32| {
            over.iter().all(|r| r.x >= x + 30.0 || r.right() <= x || r.y >= y + 20.0 || r.bottom() <= y)
        };
        let tried = (10..=80).any(|x| (10..=70).any(|y| is_free(x as f32, y as f32)));
        assert_eq!(free(&over), tried, "{over:?}");
        found[usize::from(tried)] += 1;
    }
    assert!(found.iter().all(|n| *n > 20), "{found:?}");
}
