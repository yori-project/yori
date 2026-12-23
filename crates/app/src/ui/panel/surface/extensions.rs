//! Host navigation and trusted actions stay outside publisher content.
use super::*;
use crate::panel::browser::{Category, Entry, Intent, Nav, Tab};
mod details;
mod markdown;
mod pins;
mod reader;
mod review;
mod screenshots;
#[cfg(test)]
mod tests;
pub(in crate::ui) use screenshots::enlarged;

/// The back arrow's side.
const BACK: f32 = 28.;
/// Room for the report form, or a card and the pager.
const SHORTEST: f32 = 370.;

/// How tall the section is in `column`, seen through `view`.
pub(in crate::ui) fn height(c: &mut Canvas, p: &Panel, column: Rect, view: Rect) -> f32 {
    let area = Rect { y: view.y, h: view.h.max(SHORTEST), ..column };
    (content(c, p, area, view) - area.y).max(view.h)
}

pub(in crate::ui) fn draw(c: &mut Canvas, p: &Panel, area: Rect, view: Rect) {
    let start = c.s.hits.len();
    content(c, p, area, view);
    // Use the full control rectangles before Settings clips them for pointer input.
    for control in &c.s.hits[start..] {
        if let Target::Panel(_, hit) = control.target
            && hit != Hit::Background
        {
            let rect = control.rect;
            let shift = (rect.bottom() - view.bottom()).max(0.) + (rect.y - view.y).min(0.);
            let offset = (view.y - area.y + shift).clamp(0., area.h - view.h);
            c.s.extension_controls.push((hit, offset));
        }
    }
}

/// What the section shows, from `area`'s top; where it ends.
fn content(c: &mut Canvas, p: &Panel, area: Rect, view: Rect) -> f32 {
    let row = Rect { h: 34., ..area };
    let b = &p.browser;
    if b.loading.is_some() {
        title(c, row, "Loading extensions…");
    } else if let Some(intent) = b.confirm {
        confirm(c, p, row, intent)
    } else if p.setting_up() {
        return review::draw(c, p, area, view);
    } else if let Some(entry) = b.selected() {
        let Some(category) = b.report else { return details::draw(c, p, area, view, entry) };
        report(c, p, row, entry, category)
    } else {
        list(c, p, area)
    }
    area.bottom()
}
fn title_type(c: &Canvas) -> Type {
    Type { face: Face::UiSemibold, size: c.look.ui_size + 9., colour: c.ui().text }
}
fn title(c: &mut Canvas, r: Rect, text: &str) {
    c.fitted(r, title_type(c), text);
}
/// The ← at the start of `row`; the room after it.
fn back(c: &mut Canvas, p: &Panel, row: Rect) -> Rect {
    let at = Rect { y: row.y + (row.h - BACK) / 2., w: BACK, h: BACK, ..row };
    let hit = Hit::Browse(Nav::Back);
    let target = Target::Panel(p.generation, hit);
    let ui = c.ui();
    crate::ui::back_button::draw(c.s, ui, at, ui.pane, c.look.hover.as_ref() == Some(&target));
    if p.browser.focus == Some(hit) {
        c.s.boxed(at, ui.focus.with_alpha(0.), ui.focus, 1., BACK / 2.);
    }
    c.s.hit_area(at, target, "Back");
    Rect { x: at.right() + 12., w: row.w - BACK - 12., ..row }
}
fn line(c: &mut Canvas, r: Rect, text: &str) {
    c.fitted(r, Type { face: Face::Ui, size: c.look.ui_size, colour: c.ui().secondary }, text);
}
fn right(r: Rect, w: f32) -> Rect {
    Rect { x: r.right() - w, w, ..r }
}
fn below(r: Rect, dy: f32) -> Rect {
    Rect { y: r.y + dy, ..r }
}
fn nav(c: &mut Canvas, p: &Panel, r: Rect, action: Nav, label: &str) {
    control(c, p, r, Hit::Browse(action), label);
}
fn control(c: &mut Canvas, p: &Panel, r: Rect, hit: Hit, label: &str) {
    let ui = c.ui();
    let target = Target::Panel(p.generation, hit);
    let primary = matches!(
        hit,
        Hit::Browse(Nav::Begin(Intent::Review) | Nav::Proceed | Nav::Browser) | Hit::Inspect | Hit::Install
    );
    let active = match hit {
        Hit::Browse(Nav::Tab(tab)) => tab == p.browser.tab,
        Hit::Browse(Nav::Report(category)) => Some(category) == p.browser.report,
        Hit::Scope(scope) => p.allowed(scope),
        _ => false,
    };
    let hover = c.look.hover.as_ref() == Some(&target);
    let (fill, colour, border) = if primary {
        (ui.accent, ui.text_on_accent, ui.accent)
    } else if active {
        (ui.selected, ui.accent, ui.selected)
    } else if hover {
        (ui.selected, ui.text, ui.selected)
    } else {
        (ui.pane, ui.text, ui.button_border)
    };
    let outline = if p.browser.focus == Some(hit) { ui.focus } else { border };
    c.s.boxed(r, fill, outline, 1., 7.);
    c.fitted(
        Rect { x: r.x + 10., w: r.w - 20., ..r },
        Type { face: Face::UiMedium, size: c.look.ui_size, colour },
        label,
    );
    c.s.hit_area(r, target, label);
}
fn list(c: &mut Canvas, p: &Panel, area: Rect) {
    let b = &p.browser;
    let row = Rect { h: 34., ..area };
    let field = toolbar(c, p, row);
    let space = if b.query.is_empty() { 0. } else { 128. };
    editor(c, p, Rect { w: field.w - space, ..field }, Field::Search, ("Search extensions", &b.query, false));
    if space > 0. {
        nav(c, p, right(field, 120.), Nav::Clear, "Clear search")
    }
    let mut top = below(field, 46.);
    if let Some(status) = b.catalog.status {
        line(c, top, status);
        top = below(top, 40.);
    }
    let count = b.rows().count();
    let height = if area.h < 450. { 94. } else { 118. };
    let size = (((area.bottom() - top.y - 50.) / height) as usize).max(1);
    let page = b.page.min(count.saturating_sub(1) / size);
    let start = page * size;
    if count == 0 {
        line(c, top, empty(p))
    }
    for (i, item) in b.rows().enumerate().skip(start).take(size) {
        let rect = Rect { y: top.y + (i - start) as f32 * height, h: height - 8., ..top };
        card(c, p, rect, i, item)
    }
    if count > size {
        pager(c, p, Rect { y: area.bottom() - 44., ..row }, page, count.div_ceil(size));
    }
}
fn toolbar(c: &mut Canvas, p: &Panel, row: Rect) -> Rect {
    let mut x = row.x;
    for (tab, name) in [(Tab::Discover, "Discover"), (Tab::Installed, "Installed"), (Tab::Updates, "Updates")] {
        nav(c, p, Rect { x, w: 102., ..row }, Nav::Tab(tab), name);
        x += 110.;
    }
    let actions = if x + 248. <= row.right() { row } else { below(row, 46.) };
    nav(c, p, Rect { x: actions.right() - 248., w: 90., ..actions }, Nav::Refresh, "Refresh");
    nav(c, p, right(actions, 150.), Nav::Begin(Intent::Url), "Install from URL");
    below(actions, 46.)
}

fn empty(p: &Panel) -> &'static str {
    if p.browser.tab != Tab::Installed && !p.browser.catalog.available {
        return "Refresh to load a verified catalog.";
    }
    if !p.browser.query.is_empty() {
        return "No matching extensions";
    }
    match p.browser.tab {
        Tab::Discover => "No published extensions here yet. You can still review a GitHub URL.",
        Tab::Updates => "No listed updates. Check direct installations under Installed.",
        Tab::Installed => "No installed extensions. Browse Discover to get started.",
    }
}
fn pager(c: &mut Canvas, p: &Panel, row: Rect, index: usize, pages: usize) {
    line(c, row, &format!("{} / {pages}", index + 1));
    if index > 0 {
        nav(c, p, Rect { x: row.right() - 218., w: 112., ..row }, Nav::Page(index - 1), "Previous")
    }
    if index + 1 < pages {
        nav(c, p, right(row, 98.), Nav::Page(index + 1), "Next")
    }
}
fn card(c: &mut Canvas, p: &Panel, r: Rect, i: usize, entry: &Entry) {
    let hit = Hit::Browse(Nav::Details(i));
    let target = Target::Panel(p.generation, hit);
    let ui = c.ui();
    let edge = if p.browser.focus == Some(hit) || c.look.hover.as_ref() == Some(&target) {
        ui.focus
    } else {
        ui.dialog_border
    };
    c.s.boxed(r, ui.dialog, edge, 1., 10.);
    let row = Rect::new(r.x + 14., r.y + (r.h - 76.) / 2., r.w - 28., 24.);
    let pins = pins::of(c, entry);
    let m = &entry.package;
    c.fitted(
        Rect { w: row.w - pins.width - 12., ..row },
        Type { face: Face::UiSemibold, size: c.look.ui_size + 4., colour: ui.text },
        &m.name,
    );
    pins.draw(c, right(row, pins.width));
    line(c, below(row, 26.), entry.description());
    line(c, below(row, 51.), &format!("{}   ·   {}   ·   {}", entry.publisher(), m.version, m.repository));
    c.s.hit_area(r, target, &m.name);
}
fn confirm(c: &mut Canvas, p: &Panel, row: Rect, intent: Intent) {
    title(c, row, "Close the open extension?");
    line(c, below(row, 52.), "Unsaved and memory-only changes will be lost. Saved data stays private.");
    line(
        c,
        below(row, 84.),
        if intent == Intent::Remove {
            "Next, confirm removal."
        } else {
            "Cancel to return and copy anything you need."
        },
    );
    nav(c, p, Rect { w: 192., ..below(row, 142.) }, Nav::Proceed, "Close and continue");
    nav(c, p, Rect { x: row.x + 206., w: 98., ..below(row, 142.) }, Nav::Back, "Cancel");
}
fn report(c: &mut Canvas, p: &Panel, row: Rect, e: &Entry, category: Category) {
    let heading = back(c, p, row);
    title(c, heading, "Report an extension");
    let m = &e.package;
    line(c, below(row, 46.), &format!("{}    ·    {}", m.name, m.version));
    line(c, below(row, 74.), &m.repository);
    for (i, (choice, name)) in
        [(Category::Bug, "Bug"), (Category::Listing, "Listing"), (Category::Security, "Security")]
            .into_iter()
            .enumerate()
    {
        nav(c, p, Rect { x: row.x + 120. * i as f32, w: 112., ..below(row, 122.) }, Nav::Report(choice), name);
    }
    let (copy, button) = if category == Category::Security {
        ("Private vulnerability report. No fields are sent.", "Open private advisory")
    } else {
        ("Public issue with the name, version, repository and category above.", "Open issue in browser")
    };
    line(c, below(row, 172.), copy);
    line(c, below(row, 200.), "Edit the description and submit on GitHub. Leave out private information.");
    line(c, below(row, 228.), "github.com/yori-project/plugins");
    nav(c, p, Rect { w: 235., ..below(row, 276.) }, Nav::Browser, button);
}
