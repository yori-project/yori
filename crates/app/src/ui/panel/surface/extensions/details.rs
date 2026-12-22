use super::*;
use crate::ui::scene::Item;
pub(super) fn draw(c: &mut Canvas, p: &Panel, area: Rect, e: &Entry) {
    let row = Rect { h: 34., ..area };
    nav(c, p, Rect { w: 80., ..row }, Nav::Back, "Back");
    nav(c, p, right(row, 90.), Nav::Report(Category::Bug), "Report");
    let status = Rect { x: row.x + 88., w: row.w - 186., ..row };
    badge(c, status, e);
    if fixture() && !e.package.approval.permitted() {
        c.s.hit_area(status, Target::Panel(p.generation, Hit::Background), e.package.approval.label());
    }
    let top = release(c, p, row, e);
    description(c, p, top, e, area);
}

fn description(c: &mut Canvas, p: &Panel, top: Rect, e: &Entry, area: Rect) {
    let row = Rect { h: 34., ..area };
    let media = e.listing.is_some();
    let wide = media && row.w >= 710. && area.h >= 460.;
    let text = if wide { Rect { w: row.w * 0.49, ..top } } else { top };
    let lines = copy(c, e, text.w);
    let count = (((area.bottom() - top.y - 60.) / 25.) as usize).max(1);
    let pages = lines.len().div_ceil(count) + usize::from(!wide && media);
    let page = p.browser.section.min(pages - 1);
    if !wide && media && page == pages - 1 {
        image(c, p, top, e, area.bottom())
    } else {
        for (i, (style, value)) in lines.iter().skip(page * count).take(count).enumerate() {
            c.fitted(Rect { h: 25., ..below(text, 25. * i as f32) }, *style, value);
        }
        if wide {
            image(c, p, right(top, top.w * 0.47), e, area.bottom())
        }
    }
    if pages > 1 {
        pager(c, p, Rect { y: area.bottom() - 44., ..row }, page, pages);
    }
}
fn release(c: &mut Canvas, p: &Panel, row: Rect, e: &Entry) -> Rect {
    let head = below(row, 48.);
    let stacked = head.w < 570.;
    let buttons = if stacked { below(head, 40.) } else { head };
    let room = if stacked {
        0.
    } else if p.browser.tab == Tab::Installed {
        424.
    } else {
        252.
    };
    title(c, Rect { w: row.w - room, ..head }, &e.package.name);
    let bottom = actions(c, p, buttons, e);
    line(
        c,
        below(bottom, 36.),
        &format!("{}    ·    {}    ·    {}", e.publisher(), e.package.version, e.package.repository),
    );
    below(bottom, 80.)
}

fn actions(c: &mut Canvas, p: &Panel, head: Rect, e: &Entry) -> Rect {
    let installed = p.browser.catalog.installed.iter().any(|old| old.package.fingerprint == e.package.fingerprint);
    if installed {
        nav(c, p, Rect { x: head.right() - 246., w: 88., ..head }, Nav::Begin(Intent::Remove), "Remove");
    }
    if !e.package.approval.permitted() {
        if installed && p.browser.tab == Tab::Installed {
            nav(c, p, right(head, 150.), Nav::Begin(Intent::Latest), "Check latest");
        } else {
            line(c, right(head, 150.), e.package.approval.label());
        }
    } else if installed && p.browser.tab == Tab::Installed {
        nav(c, p, right(head, 150.), Nav::Begin(Intent::Latest), "Check latest");
        let review = if head.w < 412. { below(head, 42.) } else { Rect { x: head.right() - 412., ..head } };
        nav(c, p, Rect { w: 158., ..review }, Nav::Begin(Intent::Review), "Review & open");
        return review;
    } else {
        let label = if installed {
            "Review & open"
        } else if p.browser.update(e) {
            "Review update"
        } else {
            "Review release"
        };
        nav(c, p, right(head, 150.), Nav::Begin(Intent::Review), label);
    }
    head
}
fn image(c: &mut Canvas, p: &Panel, area: Rect, e: &Entry, bottom: f32) {
    let Some(listing) = &e.listing else { return };
    let n = listing.images.len();
    let index = p.browser.image % n;
    let height = (bottom - area.y - 104.).min(area.w * 0.65);
    let rect = Rect { h: height, ..area };
    c.s.boxed(rect, c.ui().pane, c.ui().dialog_border, 1., 7.);
    c.s.items.push(Item::Svg { rect, svg: listing.images[index].clone(), dulled: false, alpha: 1. });
    let caption = below(area, height + 6.);
    line(c, caption, &format!("Screenshot   {} / {n}", index + 1));
    if n > 1 {
        nav(c, p, right(caption, 132.), Nav::Image((index + 1) % n), "Next image")
    }
}
fn copy(c: &mut Canvas, e: &Entry, width: f32) -> Vec<(Type, String)> {
    let mut rows = vec![];
    let mut paragraph = |text: &str| {
        for raw in text.lines() {
            let Some((heading, line)) = markdown(raw) else { continue };
            let style = if heading {
                Type { face: Face::UiSemibold, size: c.look.ui_size + 2., colour: c.ui().text }
            } else {
                Type { face: Face::Ui, size: c.look.ui_size, colour: c.ui().secondary }
            };
            for range in visual_rows(&line, |s| c.measure(style, s) <= width) {
                rows.push((style, line[range].into()))
            }
        }
    };
    paragraph(e.description());
    paragraph("# Optional permissions");
    if e.package.scopes.is_empty() {
        paragraph("No access requested")
    }
    for scope in &e.package.scopes {
        paragraph(&format!("- {}", scope.label()))
    }
    if let Some(listing) = &e.listing {
        paragraph("# Release notes");
        paragraph(&listing.notes);
        paragraph("# README");
        paragraph(&listing.readme);
    } else {
        paragraph("No reviewed README for this exact release.")
    }
    rows
}
// A deliberately inert subset. Omit HTML and embedded resources entirely.
fn markdown(raw: &str) -> Option<(bool, String)> {
    let line = raw.trim();
    if line.is_empty() || line.contains('<') || line.contains("![") {
        return None;
    }
    let plain = line.trim_start_matches('#').trim_start();
    let value = plain.strip_prefix("- ").map_or_else(|| plain.to_owned(), |item| format!("•  {item}"));
    Some((line.starts_with('#'), value.replace("**", "").replace('`', "")))
}
#[test]
fn publisher_copy_is_never_an_active_control() {
    assert!(markdown("![x](https://example.org/track)").is_none());
    assert!(markdown("<script>evil()</script>").is_none());
    assert_eq!(markdown("## **Heading**"), Some((true, "Heading".into())));
    assert_eq!(markdown("- [x](file:///x)"), Some((false, "•  [x](file:///x)".into())));
}
