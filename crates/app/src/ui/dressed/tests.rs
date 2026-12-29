use super::*;

fn dressed(theme: Theme) -> Dressed {
    Dressed { person: theme.clone(), theme, backgrounds: Backgrounds::default(), pictures: HashMap::new() }
}

#[test]
fn a_change_arrives_together_or_after_one_second_and_old_answers_do_not_count() {
    let now = Instant::now();
    let mut state = Dressing::default();
    let mut key = Key { folder: crate::config::layout_files::test_folder(), path: "sky.png".into(), revision: 1 };
    state.change(dressed(Theme::dark()), now);
    state.waiting.push(key.clone());
    state.change(dressed(Theme::light()), now);
    assert!(!state.swap(now + Duration::from_millis(999)));
    assert_eq!(state.shown.as_ref().unwrap().theme, Theme::dark());
    let failure = Err(crate::ui::look_assets::Failure::Invalid);
    assert!(state.received(&key, &failure, now));
    assert_eq!(state.shown.as_ref().unwrap().theme, Theme::light());
    let old = key.clone();
    key.revision += 1;
    state.waiting.push(key.clone());
    state.change(dressed(Theme::dark()), now);
    assert!(!state.received(&old, &failure, now));
    assert!(state.swap(now + Duration::from_secs(1)));
    assert_eq!(state.shown.as_ref().unwrap().theme, Theme::dark());
    assert!(state.waiting());
    assert!(state.received(&key, &failure, now + CHANGE_WITHIN));
    assert!(!state.waiting());
}

#[test]
fn superseding_selection_gets_its_own_full_second() {
    let now = Instant::now();
    let mut state = Dressing::default();
    state.change(dressed(Theme::dark()), now);
    state.waiting.push(Key { folder: crate::config::layout_files::test_folder(), path: "sky.png".into(), revision: 1 });
    state.change(dressed(Theme::light()), now);
    let again = now + Duration::from_millis(950);
    state.change(dressed(Theme::light()), again);
    assert!(!state.swap(now + CHANGE_WITHIN));
    assert!(state.swap(again + CHANGE_WITHIN));
}
