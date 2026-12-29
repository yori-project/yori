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
        sizes: Default::default(),
        root_id: None,
        nodes: Default::default(),
        theme,
        person: Theme::dark(),
        backgrounds: Default::default(),
        pictures: Default::default(),
    }
}

type Compare<'a> = dyn FnMut(&[Item], &[Item]) + 'a;

#[track_caller]
fn unchanged(w: &Workspace, base: &Scene, compare: &mut Compare) {
    let normal = scene(w);
    let nasty = scene_in(w, Some(&hostile()));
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
    let nasty = scene_in(&driver, Some(&hostile()));
    driver.on_pane_event(pane, yori_client::Event::Asking(vec![]));
    let base = scene(&driver);
    assert!(base.items.len() + 2 < normal.items.len());
    compare(&normal.items[base.items.len()..], &nasty.items[base.items.len()..]);
    let (mut member, _) = crate::ui::person_card::tests::role_card();
    member.win_mut().quick_start = None;
    let card = scene(&member);
    assert!(card.hits.iter().any(|h| matches!(h.target, Target::PersonCard(crate::model::person_card::Hit::Role(_)))));
    let nasty = scene_in(&member, Some(&hostile()));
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
fn drawn(d: Option<&Dressed>, paint: impl FnOnce(&mut crate::ui::canvas::Canvas)) -> Vec<Item> {
    with_look(d, |look, fonts| {
        let mut scene = Scene { size: (1200., 800.), ..Default::default() };
        paint(&mut crate::ui::canvas::Canvas { s: &mut scene, look, fonts });
        scene.items
    })
}
fn assert_personal(compare: &mut Compare, paint: impl Fn(&mut crate::ui::canvas::Canvas)) {
    let normal = drawn(None, &paint);
    assert!(normal.len() > 5);
    let mut look = hostile();
    let opaque = drawn(Some(&look), &paint);
    assert_eq!(normal, opaque[opaque.len() - normal.len()..]);
    look.person.ui.pane.a = 32;
    let dressed = drawn(Some(&look), paint);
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
        let scene =
            Scene { size: (1440., 900.), clear: Rgba::rgb(40, 50, 60), items: items.to_vec(), ..Default::default() };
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
            let scene = Scene { size: (800., 500.), clear, items: items.to_vec(), ..Default::default() };
            let interior = Rect::new(rect.x + 12., rect.y + 2., rect.w - 24., rect.h - 4.);
            gpu.shot(&scene, &mut fonts, 1., Some(interior)).finish().unwrap().0
        };
        assert!(over(Rgba::rgb(255, 0, 0)) == over(Rgba::rgb(0, 255, 255)));
    });
}
