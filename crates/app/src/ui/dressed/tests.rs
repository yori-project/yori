use super::*;

fn dressed(theme: Theme) -> Dressed {
    Dressed {
        active: None,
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
            self.received(&key, &Ok(texture));
        }
    }
}

#[test]
fn a_picture_never_delays_the_new_bar_or_visits_the_root_twice() {
    let mut state = Dressing::default();

    state.change(dressed(Theme::dark()));
    let mut next = dressed(Theme::light());
    next.theme.pane.bar_height = 61.;
    let layout = crate::model::layouts::read(
        r#"{"format":1,"root":{"type":"panes","look":{"background":{"image":"sky.png"}}}}"#,
    )
    .unwrap();
    next.nodes = layout.resolve_looks(&next.theme, |_| unreachable!());
    next.root_id = Some(layout.root_id().clone());
    next.sizes = crate::ui::chrome::node_sizes(&next.nodes);
    state.waiting.push(Key {
        folder: crate::config::layout_files::test_folder(),
        source: crate::model::look::Source::new("sky.png".into(), 0.),
        revision: 1,
    });
    state.change(next);
    assert_eq!(state.shown.as_ref().unwrap().theme.pane.bar_height, 61.);
    assert_eq!(state.shown.as_ref().unwrap().boxes().count(), 1);
    let current = state.waiting[0].clone();
    let stale = Key { revision: 0, ..current.clone() };
    let failed = Err(crate::ui::look_assets::Failure::Invalid);
    assert!(!state.received(&stale, &failed));
    assert!(state.waiting());
    assert!(state.received(&current, &failed));
    assert!(!state.waiting());
}

#[test]
fn first_four_moving_layers_in_file_order_even_when_the_picture_is_shared() {
    let layout = crate::model::layouts::read(
        r#"{"format":1,"root":{"type":"row","look":{"background":[
        {"image":"z.gif"},{"image":"a.gif","plays":"never"},{"image":"z.gif","plays":"focused"}]},
        "children":[{"type":"panes","look":{"background":[{"image":"b.gif"},{"image":"c.gif"},{"image":"a.gif"}]}}]}}"#,
    )
    .unwrap();
    let mut d = dressed(Theme::dark());
    d.nodes = layout.resolve_looks(&d.theme, |_| unreachable!());
    let (picked, notice) = d.moving_layers(|_| true);
    assert_eq!(picked.iter().map(|p| p.source.path.as_str()).collect::<Vec<_>>(), ["z.gif", "z.gif", "b.gif", "c.gif"]);
    assert!(notice.unwrap().in_english().contains("four"));
    assert_eq!(picked[0].plays, crate::model::look::Plays::Always);
    assert_eq!(picked[1].plays, crate::model::look::Plays::Focused);
    assert!(d.moving_layers(|_| false).0.is_empty());
}
