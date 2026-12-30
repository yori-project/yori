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
fn moving_layers_in_file_order_even_when_the_picture_is_shared() {
    let layout = crate::model::layouts::read(
        r#"{"format":1,"root":{"type":"row","look":{"background":[
        {"image":"z.gif"},{"image":"a.gif","plays":"never"},{"image":"z.gif","plays":"focused"}]},
        "children":[{"type":"panes","look":{"background":[{"image":"b.gif"},{"image":"c.gif"},{"image":"a.gif"}]}}]}}"#,
    )
    .unwrap();
    let mut d = dressed(Theme::dark());
    d.nodes = layout.resolve_looks(&d.theme, |_| unreachable!());
    let picked: Vec<_> = d.moving_layers(|_| true).collect();
    assert_eq!(
        picked.iter().map(|p| p.source.path.as_str()).collect::<Vec<_>>(),
        ["z.gif", "z.gif", "b.gif", "c.gif", "a.gif"]
    );
    assert_eq!(picked[0].plays, crate::model::look::Plays::Always);
    assert_eq!(picked[1].plays, crate::model::look::Plays::Focused);
    assert!(d.moving_layers(|_| false).next().is_none());
}

fn animated_pane_layers() -> (Dressing, Vec<crate::model::look::Picture>) {
    use crate::ui::{
        gpu::Gpu,
        look_assets::tests::{picture, remove},
    };
    let key = picture("eligible");
    let path = &key.source.path;
    {
        let file = std::fs::File::create(std::env::temp_dir().join(path)).unwrap();
        let mut gif = image::codecs::gif::GifEncoder::new(file);
        for _ in 0..2 {
            gif.encode_frame(image::Frame::new(image::RgbaImage::new(1, 1))).unwrap();
        }
    }
    let layout = crate::model::layouts::read(
        &serde_json::json!({
            "format":1, "root":{"type":"panes", "look":{"each-pane":{
                "background":{"image":path,"plays":"focused"},
                "focused":{"background":{"image":path}}
            }}}
        })
        .to_string(),
    )
    .unwrap();
    let mut look = dressed(Theme::dark());
    look.nodes = layout.resolve_looks(&look.theme, |_| unreachable!());
    let layers: Vec<_> = look.moving_layers(|_| true).cloned().collect();
    assert_eq!(layers.len(), 2);
    let mut state =
        Dressing { sources: vec![key.clone()], waiting: vec![key.clone()], shown: Some(look), ..Default::default() };
    state.load_pictures(&Gpu::new(wgpu::Instance::default(), None).unwrap());
    remove(&key);
    (state, layers)
}

#[test]
#[ignore = "requires a graphics adapter"]
fn playback_only_grants_drawn_eligible_layers_and_remembers_failures() {
    use crate::model::{layout::Rect, look::Paint};
    use crate::ui::{
        frame_pacing::Motion,
        look_assets::Failure,
        scene::{Ink, Item, Painted, Scene},
    };
    let (mut state, layers) = animated_pane_layers();
    let mut scene = Scene::default();
    let motion = Motion { visible: true, focused: true, reduced: false };
    let mut slots = 1;
    state.playback.presented(&scene);
    state.allocate_playback(&mut slots, motion);
    assert_eq!(slots, 1);
    for layer in &layers {
        scene.items.push(Item::Paint(Arc::new(Painted {
            rect: Rect::new(0., 0., 1., 1.),
            corners: [0.; 4],
            ink: Ink::Layer(Arc::new(Paint::Image(layer.clone()))),
            texture: None,
        })));
        state.playback.presented(&scene);
        state.allocate_playback(&mut slots, Motion { visible: false, ..motion });
        assert_eq!(slots, 1);
        state.allocate_playback(&mut slots, Motion { focused: false, ..motion });
    }
    assert_eq!(slots, 0);
    assert_eq!(state.playback.players[0].position, layers[1].position);
    assert!(state.playback.notice.is_none());
    slots = 1;
    assert!(state.allocate_playback(&mut slots, motion));
    assert_eq!(state.playback.players[0].position, layers[0].position);
    assert!(state.playback.notice.is_some());
    state.stop_player(0, Failure::SlowAnimation);
    slots = 1;
    state.allocate_playback(&mut slots, motion);
    assert_eq!(state.playback.players[0].position, layers[1].position);
    state.stop_player(0, Failure::SlowAnimation);
    assert_eq!(state.problem_count(), 1);
    state.plan_playback();
    assert!(state.playback.players.is_empty());
}
