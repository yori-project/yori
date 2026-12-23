use super::*;

#[test]
fn short_window_keeps_every_decision_reachable() {
    let lines: Vec<_> = (0..25).map(|_| Text("Text".into())).collect();
    let room = 400. - 136. - 50.;
    let mut seen = 0;
    for n in 0..25 {
        let (first, count) = page(&lines, n, room);
        assert!(((count + 1) as f32) * SPACING <= room);
        assert_eq!(first, seen);
        seen += count;
        if seen >= lines.len() {
            break;
        }
    }
    assert!(seen >= lines.len());
}
