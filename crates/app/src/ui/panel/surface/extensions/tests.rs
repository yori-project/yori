use super::*;
use crate::model::{icon::Icon, keymap::Platform, theme::Theme};
use crate::panel::{
    browser::{Browser, Catalog, Listing},
    package,
};
use crate::ui::{scene::Item, terminal::Terminals};
use std::sync::Arc;

/// A Discover list of one extension with a long README and two screenshots.
fn browsing() -> Panel {
    let mut package = (*package::fixtures().remove(0)).clone();
    package.approval = package::Approval::Approved;
    let icon = Icon::parse("codex.png", crate::model::icon::bundled("codex.png").unwrap()).unwrap();
    let listing = Listing {
        official: true,
        publisher: "Sample Publisher".into(),
        description: "A short description.".into(),
        readme: (1..=80).map(|n| format!("- README line {n}\n")).collect(),
        notes: "Fixed a thing.".into(),
        images: vec![icon.clone(), icon],
    };
    let entry = Entry { package: Arc::new(package), listing: Some(Arc::new(listing)) };
    let catalog = Catalog { available: true, listed: vec![entry], ..Default::default() };
    let mut panel = Panel::default();
    panel.browser = Browser { open: true, catalog, ..Default::default() };
    panel
}

fn on_canvas<T>(draw: impl FnOnce(&mut Canvas) -> T) -> (Scene, T) {
    let theme = Theme::dark();
    let terminals = Terminals::default();
    let look = Look {
        languages: &crate::language::Languages::default(),
        theme: &theme,
        dressed: None,
        mono_size: 13.,
        ui_size: 13.,
        cell: (8., 20.),
        platform: Platform::Mac,
        focused: true,
        hover: None,
        hover_in: None,
        pointer: (-1., -1.),
        terminals: &terminals,
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    let mut scene = Scene { size: (1200., 800.), ..Default::default() };
    let drawn = draw(&mut Canvas { s: &mut scene, look: &look, fonts: &mut Fonts::bundled() });
    (scene, drawn)
}

const VIEW: Rect = Rect { x: 0., y: 100., w: 780., h: 500. };

/// The section scrolled by `scroll`, and how tall it is.
fn section(p: &Panel, width: f32, scroll: f32) -> (Scene, f32) {
    on_canvas(|c| {
        let column = Rect { w: width, ..VIEW };
        let total = height(c, p, column, VIEW);
        *c.s = Scene { size: c.s.size, ..Default::default() };
        draw(c, p, Rect { y: VIEW.y - scroll, h: total, ..column }, VIEW);
        total
    })
}

fn texts(s: &Scene) -> Vec<&str> {
    s.items
        .iter()
        .filter_map(|item| if let Item::Text { text, .. } = item { Some(text.text()) } else { None })
        .collect()
}

fn control(s: &Scene, label: &str) -> Rect {
    s.hits.iter().find(|hit| hit.label.text() == label).unwrap_or_else(|| panic!("no {label}")).rect
}

#[test]
fn only_a_status_worth_saying_comes_between_search_and_the_catalogue() {
    let mut panel = browsing();
    let name = panel.browser.rows().next().unwrap().package.name.clone();
    let gap = |p: &Panel| {
        let (s, _) = section(p, 780., 0.);
        control(&s, &name).y
            - s.hits.iter().find(|h| matches!(h.target, Target::Panel(_, Hit::Edit(_)))).unwrap().rect.bottom()
    };
    assert_eq!(gap(&panel), 12.);
    panel.browser.catalog.status = Some(says::saved_catalog());
    assert_eq!(gap(&panel), 52.);
    assert!(texts(&section(&panel, 780., 0.).0).contains(&says::saved_catalog().in_english().as_str()));
}

#[test]
fn an_extensions_page_scrolls_to_the_end_of_its_readme() {
    let mut panel = browsing();
    panel.browser.detail = Some(0);
    for width in [780., 340.] {
        let (s, total) = section(&panel, width, 0.);
        assert!(total > VIEW.h);
        assert!(texts(&s).contains(&"Approved") && !texts(&s).contains(&"README line 80"));
        assert!(!s.hits.iter().any(|h| matches!(h.label.text(), "Next" | "Previous")));
        assert!(s.hits.iter().all(|h| h.rect.right() <= width + 0.5), "{:?}", s.hits);
        let (s, _) = section(&panel, width, total - VIEW.h);
        assert!(texts(&s).contains(&"README line 80") && !texts(&s).contains(&"README line 1"));
    }
}

#[test]
fn a_small_screenshot_opens_large_over_the_whole_window() {
    let mut panel = browsing();
    panel.browser.detail = Some(0);
    let small = control(&section(&panel, 780., 0.).0, "Screenshot 2 of 2");
    assert!(small.h <= 160.);
    let large = |p: &Panel| on_canvas(|c| enlarged(c.s, p, c.look, c.fonts)).0;
    assert!(large(&panel).items.is_empty());
    panel.browser.image = Some(1);
    let s = large(&panel);
    let picture = s.items.iter().find_map(|item| if let Item::Svg { rect, .. } = item { Some(*rect) } else { None });
    assert!(picture.unwrap().h > small.h);
    let shows = |x, y| s.hit(x, y).unwrap().target.clone();
    let act = |image| Target::Panel(panel.generation, Hit::Browse(Nav::Image(image)));
    assert_eq!(shows(1., 1.), act(None));
    let next = control(&s, "Next");
    assert_eq!(shows(next.x + 1., next.y + 1.), act(Some(0)));
    panel.browser.detail = None;
    assert!(large(&panel).items.is_empty(), "only over its own page");
}

#[test]
fn a_review_asks_before_it_shows_fingerprints_and_fits_the_page() {
    let mut package = (*package::fixtures().remove(0)).clone();
    package.approval = package::Approval::Approved;
    let requests: Vec<_> = package.scopes.iter().map(|scope| says::allow(scope.label()).in_english()).collect();
    let panel = Panel::reviewing(Arc::new(package));
    for width in [780., 340.] {
        let (s, total) = section(&panel, width, 0.);
        let install = control(&s, "Install approved release");
        assert!(requests.iter().all(|request| control(&s, request).y < install.y));
        assert!(install.bottom() < VIEW.bottom(), "within reach without scrolling");
        assert!(s.hits.iter().all(|h| h.rect.right() <= width + 0.5), "{:?}", s.hits);
        let end = section(&panel, width, total - VIEW.h).0;
        assert!(texts(&end).contains(&"Details") && texts(&end).contains(&"Asset SHA-256"));
    }
}

#[test]
fn beside_the_panes_there_is_only_ever_a_running_extension_under_its_name() {
    let side = |p: &Panel| on_canvas(|c| crate::ui::panel::draw(c.s, p, VIEW, c.look, c.fonts)).0;
    let mut panel = Panel::reviewing(package::fixtures().remove(0));
    panel.browser.open = false;
    assert!(!panel.running());
    panel.exit_browser();
    assert!(side(&panel).items.is_empty());
    panel.run_sample();
    let name = panel.package().unwrap().name.clone();
    assert!(texts(&side(&panel)).contains(&name.as_str()));
}

#[test]
fn ordinary_automation_has_no_panel_labels() {
    let panel = Panel::default();
    for hit in [Hit::Edit(Field::Input(1)), Hit::Button(1, 2)] {
        let (_, label) = on_canvas(|c| control_label(c.look, &panel, hit, Theirs::name("private").into()));
        assert!(label.text().is_empty());
    }
}

#[test]
fn a_blank_line_in_code_keeps_its_height() {
    let height = |code: &str| {
        let at = Rect { h: 0., ..VIEW };
        on_canvas(|c| {
            let mut reader = reader::Reader::new(at, VIEW);
            reader.publisher(c, code);
            reader.bottom() - at.y
        })
        .1
    };
    assert_eq!(height("```\none\n\ntwo\n```"), height("```\none\nand\ntwo\n```"));
}
