use super::*;

fn dressed(theme: Theme) -> Dressed {
    Dressed {
        sizes: Default::default(),
        root_id: None,
        nodes: Default::default(),
        person: theme.clone(),
        theme,
        backgrounds: Backgrounds::default(),
        pictures: HashMap::new(),
    }
}

#[test]
fn a_change_arrives_together_or_after_one_second_and_old_answers_do_not_count() {
    let now = Instant::now();
    let mut state = Dressing::default();
    let mut key = Key {
        folder: crate::config::layout_files::test_folder(),
        source: crate::model::look::Source::new("sky.png".into(), 0.),
        revision: 1,
    };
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
    state.waiting.push(Key {
        folder: crate::config::layout_files::test_folder(),
        source: crate::model::look::Source::new("sky.png".into(), 0.),
        revision: 1,
    });
    state.change(dressed(Theme::light()), now);
    let again = now + Duration::from_millis(950);
    state.change(dressed(Theme::light()), again);
    assert!(!state.swap(now + CHANGE_WITHIN));
    assert!(state.swap(again + CHANGE_WITHIN));
}

#[test]
fn theme_and_solid_only_looks_release_paint() {
    let now = Instant::now();
    let mut state = Dressing::default();
    let mut look = dressed(Theme::dark());
    use crate::model::{
        look::{Gradient, Paint, Shape},
        theme::Rgba,
    };
    look.backgrounds.root = Some(vec![Arc::new(Paint::Gradient(Gradient {
        shape: Shape::Linear(90.),
        opacity: 1.,
        stops: vec![(0., Rgba::default()), (1., Rgba::default())],
    }))]);
    state.change(look, now);
    assert!(state.needs_paint());
    state.change(dressed(Theme::dark()), now);
    assert!(!state.needs_paint());
    let mut solid = dressed(Theme::light());
    solid.backgrounds.panes = Some(vec![Arc::new(Paint::Color(Rgba::rgb(1, 2, 3)))]);
    state.change(solid, now);
    assert!(!state.needs_paint());
}

#[test]
fn a_deferred_shot_stays_with_the_measured_window_even_when_it_closes() {
    let mut dressing = Dressing::default();
    let window = crate::model::layout::WindowId(2);
    let (reply, rx) = std::sync::mpsc::channel();
    dressing.defer_shot(window, crate::automation::Request { body: serde_json::json!({"cmd":"shot"}), reply });
    assert_eq!(dressing.shots[0].body["window"], window.to_string());
    dressing.window_closed(window);
    assert_eq!(rx.recv().unwrap()["ok"], false);
}

impl Dressing {
    pub(in crate::ui) fn load_pictures(&mut self, gpu: &super::super::gpu::Gpu) {
        use super::super::look_assets::{Assets, tests::upload};
        let mut assets = Assets::default();
        assets.plan(self.sources.iter(), 1536);
        while let Some(key) = self.waiting.first().cloned() {
            let texture = upload(&mut assets, gpu, &key);
            self.received(&key, &Ok(texture), Instant::now());
        }
    }
}
