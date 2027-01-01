use super::*;
use crate::model::{
    commands::Command,
    layout_card::{CardAbout, LayoutCard},
    workspace::{Asked, Prompt, SshCard},
};
use crate::ui::dressed::Dressed;

fn hostile() -> Dressed {
    fn flatten(value: &mut toml::Value) {
        match value {
            toml::Value::String(word) if word.starts_with('#') => *word = "#111111".into(),
            toml::Value::Table(t) => t.iter_mut().for_each(|(_, v)| flatten(v)),
            toml::Value::Array(v) => v.iter_mut().for_each(flatten),
            _ => {}
        }
    }
    let mut file = toml::Value::Table(include_str!("../../../../themes/yori-dark.toml").parse().unwrap());
    flatten(&mut file);
    let mut theme = Theme::dark();
    assert!(theme.apply(&toml::to_string(&file).unwrap()).is_empty());
    Dressed {
        active: None,
        sizes: Default::default(),
        root_id: None,
        nodes: Default::default(),
        theme,
        person: Theme::dark(),
        backgrounds: Default::default(),
        pictures: Default::default(),
    }
}

fn hostile_frame(w: &Workspace) -> Scene {
    with_look(None, |plain, fonts| {
        let mut dressed = hostile();
        let layout = read(
            r#"{"format":1,"root":{"type":"panes","look":{
            "ui-font":{"family":"IBM Plex Mono","size":21},
            "heading-font":{"family":"IBM Plex Mono","size":24}
        }}}"#,
        )
        .unwrap();
        dressed.nodes = layout.resolve_looks(&dressed.theme, |_| unreachable!());
        let id = layout.root_id();
        let set = fonts.install(&dressed.nodes[id].fonts, &Default::default(), 13., &mut Vec::new());
        dressed.sizes = crate::ui::chrome::node_sizes(&dressed.nodes);
        std::sync::Arc::make_mut(&mut dressed.sizes).get_mut(id).unwrap().font = Some(set);
        dressed.root_id = Some(id.clone());
        dressed.active = Some((fonts.active(), fonts.personal(13.)));
        let mut look = plain.for_region(&dressed.theme);
        look.dressed = Some(dressed.root());
        let scene = build(w, &look, fonts);
        assert_eq!(fonts.set_id(), 0);
        assert!(
            scene.items.iter().any(|item| matches!(item, Item::Text { face: crate::ui::text::Face::Bound(..), .. }))
        );
        scene
    })
}

type Compare<'a> = dyn FnMut(&[Item], &[Item]) + 'a;

#[track_caller]
fn unchanged(w: &Workspace, base: &Scene, compare: &mut Compare) {
    let normal = scene(w);
    let nasty = hostile_frame(w);
    let start = normal.items.iter().zip(&base.items).take_while(|(a, b)| a == b).count();
    assert!(normal.items.len() > start + 2, "the prompt must be visible");
    assert_ne!(normal.items[..start], nasty.items[..start], "the layout must change behind it");
    compare(&normal.items[start..], &nasty.items[start..]);
}

#[test]
fn access_and_layout_errors_keep_the_persons_ink() {
    dialogs(&mut |normal, hostile| assert_eq!(normal, hostile));
}

fn dialogs(compare: &mut Compare) {
    let (mut driver, pane) = asked::asked(r#"{"type":"panes"}"#);
    let normal = scene(&driver);
    let nasty = hostile_frame(&driver);
    driver.on_pane_event(pane, yori_client::Event::Asking(vec![]));
    let base = scene(&driver);
    assert!(base.items.len() + 2 < normal.items.len());
    compare(&normal.items[base.items.len()..], &nasty.items[base.items.len()..]);
    let (mut member, _) = crate::ui::person_card::tests::role_card();
    member.win_mut().quick_start = None;
    let card = scene(&member);
    assert!(card.hits.iter().any(|h| matches!(h.target, Target::PersonCard(crate::model::person_card::Hit::Role(_)))));
    let nasty = hostile_frame(&member);
    let backing =
        card.hits.iter().find(|h| h.target == Target::PersonCard(crate::model::person_card::Hit::Card)).unwrap().rect;
    let offset = card.items.iter().position(|item| matches!(item,Item::Rect{rect,..} if *rect==backing)).unwrap();
    assert!(card.items.len() > offset + 4);
    compare(&card.items[offset..], &nasty.items[offset..]);
    let mut plain = showing(r#"{"type":"panes"}"#);
    plain.win_mut().quick_start = None;
    let base = scene(&plain);
    let pane = plain.layout.stored_focus().unwrap();
    let machine = plain.panes[&pane].machine.clone();
    let mut w = plain;
    w.win_mut().prompt = Some(Prompt {
        text: "Install?".into(),
        confirm: "Install".into(),
        dimmed: None,
        action: Asked::InstallTailRemote { machine: machine.clone() },
        pane: Some(pane),
    });
    unchanged(&w, &base, compare);
    w.win_mut().prompt = None;
    w.win_mut().layout_card =
        Some(LayoutCard { layout: "study".into(), text: None, about: CardAbout::BadFile(read("{").unwrap_err()) });
    unchanged(&w, &base, compare);
    w.win_mut().layout_card = None;
    w.machine_settings.relay_warning = Some(machine.clone());
    unchanged(&w, &base, compare);
    w.machine_settings.relay_warning = None;
    w.win_mut().ssh_card = Some(SshCard {
        machine: machine.clone(),
        name: "Study".into(),
        text: "".into(),
        had: None,
        opens: vec![],
        saving: false,
        error: None,
    });
    unchanged(&w, &base, compare);
    w.win_mut().ssh_card = None;
    w.open_share(&machine, &yori_client::SessionId::new("a")).unwrap();
    unchanged(&w, &base, compare);
    w.share_close();
    w.run(Command::ConnectMachine, &[]).unwrap();
    unchanged(&w, &base, compare);
}
fn with_hostile<R>(d: Option<&mut Dressed>, draw: impl FnOnce(&Look, &mut Fonts) -> R) -> R {
    with_look(None, |plain, fonts| {
        let Some(d) = d else { return draw(plain, fonts) };
        let layout = d;
        let mut faces = crate::model::look::fonts::Faces::default();
        faces.ui.source = Some(crate::model::look::fonts::Source::Family("IBM Plex Mono".into()));
        faces.heading = faces.ui.clone();
        let set = fonts.install(&faces, &Default::default(), 13., &mut vec![]);
        layout.active = Some((fonts.active(), fonts.personal(13.)));
        layout.sizes = crate::ui::chrome::node_sizes(&layout.nodes);
        for size in Arc::make_mut(&mut layout.sizes).values_mut() {
            size.font = Some(set);
        }
        let mut look = plain.for_region(&layout.theme);
        look.dressed = Some(layout.root());
        let _active = fonts.enter(set.id);
        draw(&look, fonts)
    })
}
fn drawn(d: Option<&mut Dressed>, paint: impl FnOnce(&mut crate::ui::canvas::Canvas)) -> Vec<Item> {
    with_hostile(d, |look, fonts| {
        let mut scene = Scene { size: (1200., 800.), ..Default::default() };
        scene.items.active = Some(fonts.active());
        paint(&mut crate::ui::canvas::Canvas { s: &mut scene, look, fonts });
        scene.items.list
    })
}
fn assert_personal(compare: &mut Compare, paint: impl Fn(&mut crate::ui::canvas::Canvas)) {
    let normal = drawn(None, &paint);
    assert!(normal.len() > 5);
    let mut look = hostile();
    let opaque = drawn(Some(&mut look), &paint);
    assert_eq!(normal, opaque[opaque.len() - normal.len()..]);
    look.person.ui.pane.a = 32;
    let dressed = drawn(Some(&mut look), paint);
    compare(&normal, &dressed);
}

#[test]
fn the_browser_and_extension_prompts_ignore_layout_colours() {
    banners(&mut |normal, dressed| {
        assert!(matches!(dressed.first(), Some(Item::Rect {fill,..}) if fill.a==255));
        assert!(dressed.len() >= normal.len());
    });
}

fn banners(compare: &mut Compare) {
    use crate::model::browser::{
        BrowserId, BrowserMode, BrowserPane, BrowserPlace, BrowserTab, RuntimeStatus, agent::AgentConsent,
    };
    use crate::model::{
        layout::{PaneId, TabId},
        machines::MachineId,
    };
    use crate::panel::{Panel, package};
    let view = Rect::new(0., 0., 780., 500.);
    let mut panel = Panel::reviewing(package::fixtures().remove(0));
    let review = |c: &mut crate::ui::canvas::Canvas| crate::ui::panel::extensions::draw(c, &panel, view, view);
    assert!(!matches!(drawn(None,review).first(), Some(Item::Rect{rect,..}) if *rect==view));
    assert_personal(compare, review);
    panel.browser.open = false;
    panel.exit_browser();
    panel.run_sample();
    panel.access = true;
    assert_personal(compare, |c| crate::ui::panel::draw(c.s, &panel, view, c.look, c.fonts));
    let machine = MachineId::new("aaaa");
    let session = yori_client::SessionId::new("a");
    let id = BrowserId(1);
    let b = BrowserPane {
        id,
        pane: PaneId(1),
        place: BrowserPlace::Tab { place: None, tab: TabId(1) },
        mode: BrowserMode::Agent { machine: machine.clone(), session: session.clone() },
        tabs: vec![BrowserTab::new(id, String::new(), false)],
        active: 0,
        status: RuntimeStatus::Starting,
        expiry: crate::model::browser::manifest::ExpiryState::Fresh,
        agent: AgentConsent::Pending {
            machine,
            session,
            caller_terminal: "study".into(),
            created_for_ask: true,
            queue: vec![],
        },
    };
    assert_personal(compare, |c| crate::ui::browser_agent_ui::draw_consent_banner(c, &b, Rect { h: 36., ..view }));
}

#[test]
#[ignore = "needs a graphics adapter for offscreen shots"]
fn access_pixels_match_in_the_personal_theme() {
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut fonts = Fonts::bundled();
    // Isolate the question, since the layout behind its shade is meant to change.
    let mut pixels = |items: &[Item]| {
        let scene = Scene {
            size: (1440., 900.),
            clear: Rgba::rgb(40, 50, 60),
            items: items.to_vec().into(),
            ..Default::default()
        };
        gpu.shot(&scene, &mut fonts, 1., None).finish().unwrap().0
    };
    let mut compare = |normal: &[Item], hostile: &[Item]| assert!(pixels(normal) == pixels(hostile));
    dialogs(&mut compare);
}

#[test]
#[ignore = "needs a graphics adapter for offscreen shots"]
fn translucent_prompts_hide_the_layout_under_their_content() {
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut fonts = Fonts::bundled();
    banners(&mut |_, items| {
        let Item::Rect { rect, .. } = items[0] else { panic!("missing backing") };
        let mut over = |clear| {
            let scene = Scene { size: (800., 500.), clear, items: items.to_vec().into(), ..Default::default() };
            let interior = Rect::new(rect.x + 12., rect.y + 2., rect.w - 24., rect.h - 4.);
            gpu.shot(&scene, &mut fonts, 1., Some(interior)).finish().unwrap().0
        };
        assert!(over(Rgba::rgb(255, 0, 0)) == over(Rgba::rgb(0, 255, 255)));
    });
}

fn under_hostile_float() -> (T, Dressed) {
    let root = r##"{"type":"row","children":[{"type":"panes","look":{"colors":{"ui.accent":"#111111"}}}],
    "floats":[{"type":"empty","width":1440,"height":850,"at":"top","look":{"background":"#FE0102"}}]}"##;
    let mut w = showing(root);
    w.win_mut().quick_start = None;
    let layout = read(&format!(r#"{{"format":1,"root":{root}}}"#)).unwrap();
    let mut look = hostile();
    look.root_id = Some(layout.root_id().clone());
    look.nodes = layout.resolve_looks(&look.theme, |_| unreachable!());
    (w, look)
}

fn visible_control(scene: &Scene, matches: impl Fn(&Target) -> bool) {
    let hit = scene.hits.iter().find(|h| matches(&h.target) && h.rect.h > 0.).expect("missing control");
    let (x, y) = (hit.rect.x + hit.rect.w / 2., hit.rect.y + hit.rect.h / 2.);
    assert_eq!(scene.hit(x, y), Some(hit));
    let cover = scene
        .items
        .iter()
        .rposition(|i| matches!(i,Item::Rect{rect,fill,..} if *fill==Rgba::rgb(254,1,2)&&rect.contains(x,y)))
        .expect("float must cover the button");
    assert!(
        scene.items[cover + 1..]
            .iter()
            .any(|i| matches!(i,Item::Rect{rect,fill,..} if fill.a==255 && rect.contains(x,y))),
        "button hidden by the float"
    );
    assert!(scene.items[cover + 1..].iter().any(|i| matches!(i,Item::Text{text,face,..} if text.text()==hit.label.text() && !matches!(face,crate::ui::text::Face::Bound(..)))));
}

#[test]
fn browser_consent_above_a_hostile_float() {
    let (mut w, mut look) = under_hostile_float();
    let pane = w.open_browser_tab(None);
    w.browsers.panes.get_mut(&pane).unwrap().agent = crate::model::browser::agent::AgentConsent::Pending {
        machine: crate::model::machines::MachineId::new("aaaa"),
        session: yori_client::SessionId::new("a"),
        caller_terminal: "study".into(),
        created_for_ask: true,
        queue: vec![],
    };
    let scene = with_hostile(Some(&mut look), |look, fonts| build(&w, look, fonts));
    visible_control(&scene, |t| matches!(t, Target::Browser(crate::model::browser::Hit::AgentAllow(_))));
}

#[test]
fn extension_review_above_a_hostile_float() {
    use crate::panel::{Panel, package};
    let (mut w, mut dressed) = under_hostile_float();
    w.run(Command::Settings, &[]).unwrap();
    w.settings_section = crate::model::workspace::Section::Extensions;
    let mut package = (*package::fixtures().remove(0)).clone();
    package.approval = package::Approval::Approved;
    w.win_mut().panel = Panel::reviewing(Arc::new(package));
    let settings = crate::model::settings::Settings::default();
    let scene = with_hostile(Some(&mut dressed), |look, fonts| {
        let mut own = look.for_region(look.theme);
        own.form = Some(crate::ui::form::Form {
            settings: &settings,
            themes: &[],
            status: None,
            saving: false,
            editing: None,
            file: "",
            problems: &[],
            agents: vec![],
            voices: &[],
            quick_drag: None,
        });
        build(&w, &own, fonts)
    });
    visible_control(&scene, |t| {
        matches!(t, Target::Panel(_, crate::panel::Hit::Scope(_) | crate::panel::Hit::Install))
    });
}

#[test]
fn handover_result_is_personal_for_both_selection_and_pointer() {
    use crate::model::jump::{Jump, Target as Pick};
    let (mut w, _) = asked::asked(r#"{"type":"panes"}"#);
    let mut jump = Jump::new(w.jump_items(), &[], &Default::default());
    jump.type_text("kai", &[]);
    let i = (0..jump.results.len()).find(|&i| matches!(jump.result(i).unwrap().target, Pick::HandOver(_))).unwrap();
    w.win_mut().jump = Some(jump);
    for selected in [None, Some(i)] {
        w.win_mut().jump.as_mut().unwrap().selected = selected;
        let normal = scene(&w);
        let nasty = hostile_frame(&w);
        let row = nasty.hits.iter().find(|h| matches!(h.target, Target::JumpItem(idx, _) if idx == i)).unwrap().rect;
        assert!(matches!(at(&nasty, row.x + 5., row.y + 5.), Some(Target::JumpItem(idx, _)) if idx == i));
        let start = normal.items.iter().rposition(|it| matches!(it,Item::Rect{rect,..} if rect.w==640.)).unwrap();
        assert_eq!(normal.items[start..], nasty.items[start..]);
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn window_only_personal_panel_is_opaque() {
    let mut gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    with_look(None, |look, fonts| {
        let mut theme = Theme::dark();
        theme.ui.pane.a = 20;
        let look = look.for_region(&theme);
        for behind in ["see-through", "blur"] {
            let layout =
                read(&format!(r#"{{"format":1,"window":{{"behind":"{behind}"}},"root":{{"type":"panes"}}}}"#)).unwrap();
            assert!(!layout.has_look);
            let mut scene = Scene { kind: layout.window.kind, size: (80., 50.), ..Default::default() };
            look.personal_panel(&mut scene, Rect::new(0., 0., 80., 50.));
            let png = gpu.shot(&scene, fonts, 1., None).finish().unwrap().0;
            assert!(image::load_from_memory(&png).unwrap().into_rgba8().pixels().all(|p| p[3] == 255));
        }
    });
}
