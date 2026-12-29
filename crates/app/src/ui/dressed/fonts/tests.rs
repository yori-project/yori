use super::*;

fn pending() -> Dressing {
    let mut d = Dressing::default();
    d.fonts.request =
        Some(Request { folder: Folder::Scene, revision: 1, paths: vec!["slow.ttf".into()], families: vec![] });
    d.fonts.answer = Some(Arc::new(Answer::new()));
    d
}

#[test]
fn s253_hung_reader_cannot_hold_the_terminal_or_replace_fallback() {
    let mut d = pending();
    let now = Instant::now();
    let late = d.fonts.answer.clone().unwrap();
    assert!(!d.advance_fonts(now, 1));
    assert!(d.holds_frame());
    assert!(d.advance_fonts(now + BUDGET, 1));
    assert!(!d.loading_fonts());
    assert!(late.set(Arc::default()).is_ok());
    assert!(!d.advance_fonts(now + BUDGET + BUDGET, 1));
}

#[test]
fn s253_delayed_reader_after_first_frame_is_released_with_the_last_window() {
    let mut w = crate::model::workspace::tests::connected(None, vec![]);
    w.switch_layout("scene").unwrap();
    let theme = crate::model::theme::Theme::dark();
    let mut fonts = Fonts::bundled();
    let now = Instant::now();
    let mut windows = [Dressing::default(), Dressing::default()];
    let answer = Arc::new(Answer::new());
    for d in &mut windows {
        d.resolve(&w, super::super::Appearance { person: &theme, system_dark: None, user_themes: &[], revision: 1 });
        d.fonts.answer = Some(answer.clone());
        assert!(!d.advance_fonts(now, 0));
        assert!(d.advance_fonts(now + FIRST_FRAME, 0));
        assert!(!d.holds_frame() && d.loading_fonts());
        d.apply_fonts(&mut fonts, 13.);
        assert!(d.shown.as_ref().unwrap().active.is_none());
    }
    let request = windows[0].fonts.request.clone().unwrap();
    let worker = answer.clone();
    let weak = std::thread::spawn(move || {
        let batch = Arc::new(Batch::load(&request, None));
        let bytes = Arc::downgrade(&batch.files[&request.paths[0]]);
        assert!(worker.set(batch).is_ok());
        bytes
    })
    .join()
    .unwrap();
    drop(answer);
    for d in &mut windows {
        assert!(d.advance_fonts(now + FIRST_FRAME + FIRST_FRAME, 1));
        d.apply_fonts(&mut fonts, 13.);
        assert!(d.unpresented);
        assert!(d.shown.as_ref().unwrap().active.is_some());
    }
    let [first, second] = windows;
    drop(first);
    let keep = second.dimensions().unwrap().values().filter_map(|m| m.font.map(|set| set.id)).collect();
    fonts.retain_sets(&keep);
    assert!(weak.upgrade().is_some());
    drop(second);
    assert!(!fonts.retain_sets(&Default::default()).is_empty());
    assert!(weak.upgrade().is_none());
}
