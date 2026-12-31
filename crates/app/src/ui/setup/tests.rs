use super::*;
use crate::language::Languages;
use crate::model::keymap::{Keymap, Platform};
use crate::model::member_colour::contrast;
use crate::model::setup::{ChangeLine, SetupNotice, Told};
use crate::model::theme::{Rgba, Theme};
use crate::ui::scene::{Item, build};
use crate::ui::terminal::Terminals;
use yori_client::setup::{Item as SetupItem, Problem, Reason, Standing, Step};

fn asking() -> Workspace {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), Some("/home/me".into()));
    w.on_connected();
    let step = Step {
        id: "agents".into(),
        revision: 1,
        title: "Untranslated".into(),
        line: "Untranslated.".into(),
        asks: true,
        standing: Standing::NeedsSetup,
        items: vec![SetupItem { id: "codex".into(), name: "Codex".into(), problems: Vec::new() }],
        untold: Vec::new(),
    };
    let machine = w.machines.local_id().clone();
    w.on_setup(SetupNotice::Told { machine, told: Told::Steps(vec![step].into()) }, Instant::now());
    w
}

fn drawn(w: &Workspace, size: (f32, f32), languages: &Languages) -> Scene {
    drawn_in(w, size, languages, &Theme::dark())
}

fn drawn_in(w: &Workspace, size: (f32, f32), languages: &Languages, theme: &Theme) -> Scene {
    let terminals = Terminals::default();
    let look = Look {
        languages,
        theme,
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Mac,
        focused: true,
        hover: None,
        hover_in: None,
        pointer: (-1.0, -1.0),
        terminals: &terminals,
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    let mut scene = Scene { size, ..Scene::default() };
    let mut fonts = Fonts::bundled();
    if size.0 > 0.0 {
        draw(&mut scene, w, w.win().setup.as_ref().unwrap(), &look, &mut fonts);
        return scene;
    }
    build(w, &look, &mut fonts)
}

fn rect_of(scene: &Scene, hit: Hit) -> Rect {
    let target = Target::Setup(hit);
    scene.hits.iter().find(|h| h.target == target).unwrap_or_else(|| panic!("no {target:?}")).rect
}

#[test]
fn everything_on_it_can_be_clicked_and_is_inside_the_card_in_a_small_window_too() {
    let w = asking();
    let machine = w.machines.local_id().clone();
    for size in [(1120.0, 720.0), (520.0, 400.0)] {
        let scene = drawn(&w, size, &Languages::default());
        let card = rect_of(&scene, Hit::Card);
        assert!(card.y >= 0.0 && card.bottom() <= size.1, "{size:?}: {card:?}");
        for hit in [Hit::SetUp, Hit::NotNow, Hit::Changes, Hit::Tick(machine.clone())] {
            let rect = rect_of(&scene, hit.clone());
            let inside = rect.x >= card.x && rect.right() <= card.right() && rect.y >= card.y;
            assert!(inside && rect.bottom() <= card.bottom(), "{size:?} {hit:?}: {rect:?} in {card:?}");
        }
        let (not_now, changes) = (rect_of(&scene, Hit::NotNow), rect_of(&scene, Hit::Changes));
        assert!(changes.right() < not_now.x, "{size:?}: the link and the buttons keep apart");
    }
}

#[test]
fn all_that_would_be_written_can_be_read_by_scrolling() {
    let mut w = asking();
    let machine = w.machines.local_id().clone();
    w.turn_setup_changes();
    let part = |part: &str, file: &str, adds: String| yori_client::setup::PlannedPart {
        item: "codex".into(),
        part: part.into(),
        file: file.into(),
        adds,
    };
    let long = format!("{}\nthe last line", "a very long line ".repeat(200));
    let parts = vec![part("tools", "/home/me/.a", "one".into()), part("browser", "/home/me/.a", long)];
    w.on_setup(SetupNotice::Planned { machine, result: Ok(parts) }, Instant::now());
    let scene = drawn(&w, (1120.0, 720.0), &Languages::default());
    let last = scene.setup_last_line;
    assert!(last > 0, "longer than there is room for");
    w.scroll_setup(10_000, last);
    let changes = w.win().setup.as_ref().unwrap().changes.clone().unwrap();
    assert_eq!(changes.from, last);
    let lines = changes.lines(60);
    assert_eq!(lines.iter().filter(|line| matches!(line, ChangeLine::File(..))).count(), 1, "each file once");
    let piece = |line: &ChangeLine| match line {
        ChangeLine::Adds(text) | ChangeLine::Continues(text) => Some(text.clone()),
        _ => None,
    };
    let pieces: Vec<String> = lines.iter().filter_map(piece).collect();
    assert!(pieces.iter().all(|text| text.chars().count() <= 60));
    assert!(pieces.concat().contains(&"a very long line ".repeat(200)), "wrapped, and nothing left out");
    assert_eq!(lines.last(), Some(&ChangeLine::Adds("the last line".into())));
}

#[test]
fn it_hides_the_quick_start_guide_until_it_is_closed() {
    let mut w = asking();
    w.open_quick_start();
    let shows_guide = |w: &Workspace| {
        let scene = drawn(w, (0.0, 0.0), &Languages::default());
        scene.hits.iter().any(|h| matches!(h.target, Target::QuickStart(_)))
    };
    assert!(!shows_guide(&w));
    w.close_setup();
    assert!(shows_guide(&w));
}

#[test]
fn a_machine_that_needs_setup_has_a_mark_in_the_sidebar_until_it_is_answered() {
    let mut w = asking();
    let machine = w.machines.local_id().clone();
    w.close_setup();
    let marked = |w: &Workspace| {
        let scene = drawn(w, (0.0, 0.0), &Languages::default());
        scene.hits.iter().any(|h| h.target == Target::Setup(Hit::Mark(machine.clone())))
    };
    assert!(marked(&w));
    w.on_setup(SetupNotice::Told { machine: machine.clone(), told: Told::Steps(Vec::new().into()) }, Instant::now());
    assert!(!marked(&w));
}

#[test]
fn every_machine_can_be_scrolled_to_in_a_window_with_no_room_for_all() {
    let mut w = asking();
    let mut screen = w.win().setup.clone().unwrap();
    let row = screen.rows[0].clone();
    screen.rows = vec![row; 9];
    w.win_mut().setup = Some(screen);
    let ticks = |scene: &Scene| scene.hits.iter().filter(|h| matches!(h.target, Target::Setup(Hit::Tick(_)))).count();
    let scene = drawn(&w, (520.0, 400.0), &Languages::default());
    let shown = ticks(&scene);
    assert!(shown < 9);
    assert_eq!(scene.setup_last_line, 9 - shown);
    w.scroll_setup(10_000, scene.setup_last_line);
    assert_eq!(w.win().setup.as_ref().unwrap().from, 9 - shown);
    assert_eq!(ticks(&drawn(&w, (520.0, 400.0), &Languages::default())), shown, "and the last ones are drawn");
}

fn words(scene: &Scene) -> Vec<(String, Rgba)> {
    let text = |item: &Item| match item {
        Item::Text { text, colour, .. } => Some((text.text().to_string(), *colour)),
        _ => None,
    };
    scene.items.iter().filter_map(text).collect()
}

#[test]
fn the_mark_can_be_read_in_both_themes() {
    let mut w = asking();
    w.close_setup();
    for theme in [Theme::dark(), Theme::light()] {
        let scene = drawn_in(&w, (0.0, 0.0), &Languages::default(), &theme);
        let (_, colour) = words(&scene).into_iter().find(|(text, _)| text == "Set up").unwrap();
        let contrast = contrast(colour, theme.ui.window);
        assert!(contrast >= 4.5, "{}: {contrast}", theme.name);
    }
}

#[test]
fn only_a_screen_that_opened_by_itself_says_there_is_something_new() {
    let mut w = asking();
    let machine = w.machines.local_id().clone();
    w.close_setup();
    w.open_setup_of(&machine);
    let scene = drawn(&w, (1120.0, 720.0), &Languages::default());
    assert_eq!(words(&scene)[0].0, "Set up Yori");
}

#[test]
fn why_a_machine_failed_can_be_read_whole_where_it_is_cut() {
    let mut w = asking();
    let machine = w.machines.local_id().clone();
    let mut steps = w.machine_settings.setup.steps(&machine).to_vec();
    w.begin_setup();
    steps[0].standing = Standing::Failed;
    let file = format!("/home/me/{}/settings.json", "a-folder/".repeat(9));
    steps[0].items[0].problems = vec![Problem { part: "tools".into(), file, reason: Reason::NotWritable }];
    w.on_setup(SetupNotice::Told { machine: machine.clone(), told: Told::Steps(steps.into()) }, Instant::now());
    let scene = drawn(&w, (520.0, 400.0), &Languages::default());
    let hit = scene.hits.iter().find(|h| h.target == Target::Setup(Hit::Problem(machine.clone()))).unwrap();
    let whole = hit.label.text();
    assert!(whole.starts_with("~/a-folder/") && whole.ends_with("can't be written"), "{whole}");
    let cut = words(&scene).into_iter().find(|(text, _)| text.starts_with("~/a-folder/")).unwrap().0;
    assert!(crate::ui::tooltip::completes(&scene, (hit.rect.x + 2.0, hit.rect.y + 2.0), &cut), "{cut}");
}
