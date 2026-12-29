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
        title(c, row, says::loading());
    } else if let Some(intent) = b.confirm {
        confirm(c, p, row, intent)
    } else if p.setting_up() {
        let look = c.look.person_look();
        let c = &mut Canvas { s: c.s, look: &look, fonts: c.fonts };
        c.s.rect(view, c.ui().pane, 0.0);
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
fn title(c: &mut Canvas, r: Rect, text: impl Into<Said>) {
    let text = c.look.show(text);
    c.fitted_shown(r, title_type(c), text);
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
    let label = c.look.show(words::back());
    c.s.hit_area(at, target, label);
    Rect { x: at.right() + 12., w: row.w - BACK - 12., ..row }
}
fn plain(c: &Canvas) -> Type {
    Type { face: Face::Ui, size: c.look.ui_size, colour: c.ui().secondary }
}
fn line(c: &mut Canvas, r: Rect, text: impl Into<Said>) {
    let text = c.look.show(text);
    c.fitted_shown(r, plain(c), text);
}
/// Words over as many lines as they need: `gap` under the last.
fn lines(c: &mut Canvas, r: Rect, text: impl Into<Said>, gap: f32) -> Rect {
    let end = paragraph(c, r, plain(c), text);
    Rect { y: end - r.h + gap, ..r }
}
fn right(r: Rect, w: f32) -> Rect {
    Rect { x: r.right() - w, w, ..r }
}
fn below(r: Rect, dy: f32) -> Rect {
    Rect { y: r.y + dy, ..r }
}
fn nav(c: &mut Canvas, p: &Panel, r: Rect, action: Nav, label: Message) {
    control(c, p, r, Hit::Browse(action), label);
}
fn control(c: &mut Canvas, p: &Panel, r: Rect, hit: Hit, label: impl Into<Said>) {
    let label = c.look.show(label);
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
    let set = Type { face: Face::UiMedium, size: c.look.ui_size, colour };
    c.fitted_shown(Rect { x: r.x + 10., w: r.w - 20., ..r }, set, label.clone());
    c.s.hit_area(r, target, label);
}
fn list(c: &mut Canvas, p: &Panel, area: Rect) {
    let b = &p.browser;
    let row = Rect { h: 34., ..area };
    let field = toolbar(c, p, row);
    let clear = if b.query.is_empty() { 0. } else { button_width(c, says::clear_search(), 120.) + 8. };
    editor(c, p, Rect { w: field.w - clear, ..field }, Field::Search, (says::search().into(), &b.query, false));
    if clear > 0. {
        nav(c, p, right(field, clear - 8.), Nav::Clear, says::clear_search())
    }
    let mut top = below(field, 46.);
    if let Some(status) = &b.catalog.status {
        top = lines(c, top, status.clone(), 40.);
    }
    let count = b.rows().count();
    let height = if area.h < 450. { 94. } else { 118. };
    let size = (((area.bottom() - top.y - 50.) / height) as usize).max(1);
    let page = b.page.min(count.saturating_sub(1) / size);
    let start = page * size;
    if count == 0 {
        lines(c, top, empty(p), 0.);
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
    for (tab, name) in
        [(Tab::Discover, says::discover()), (Tab::Installed, says::installed()), (Tab::Updates, says::updates())]
    {
        let w = button_width(c, name.clone(), 102.);
        nav(c, p, Rect { x, w, ..row }, Nav::Tab(tab), name);
        x += w + 8.;
    }
    let refresh = button_width(c, says::refresh(), 90.);
    let install = button_width(c, says::install_from_url(), 150.);
    let both = refresh + 8. + install;
    let actions = if x + both <= row.right() { row } else { below(row, 46.) };
    nav(c, p, Rect { x: actions.right() - both, w: refresh, ..actions }, Nav::Refresh, says::refresh());
    nav(c, p, right(actions, install), Nav::Begin(Intent::Url), says::install_from_url());
    below(actions, 46.)
}

fn empty(p: &Panel) -> Message {
    if p.browser.tab != Tab::Installed && !p.browser.catalog.available {
        return says::load_first();
    }
    if !p.browser.query.is_empty() {
        return says::none_match();
    }
    match p.browser.tab {
        Tab::Discover => says::none_listed(),
        Tab::Updates => says::none_newer(),
        Tab::Installed => says::none_installed(),
    }
}
fn pager(c: &mut Canvas, p: &Panel, row: Rect, index: usize, pages: usize) {
    line(c, row, says::place(Theirs::number(index + 1), Theirs::number(pages)));
    let next = button_width(c, words::next(), 98.);
    let previous = button_width(c, words::previous(), 112.);
    if index > 0 {
        let at = Rect { x: row.right() - next - 8. - previous, w: previous, ..row };
        nav(c, p, at, Nav::Page(index - 1), words::previous())
    }
    if index + 1 < pages {
        nav(c, p, right(row, next), Nav::Page(index + 1), words::next())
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
    let name = c.look.show(Theirs::name(&m.name));
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size + 4., colour: ui.text };
    c.fitted_shown(Rect { w: row.w - pins.width - 12., ..row }, set, name.clone());
    pins.draw(c, right(row, pins.width));
    line(c, below(row, 26.), entry.description());
    line(c, below(row, 51.), joined(release(entry), Theirs::address(&m.repository)));
    c.s.hit_area(r, target, name);
}
/// Who published an extension, and its version.
fn release(entry: &Entry) -> Message {
    joined(entry.publisher(), Theirs::release(&entry.package.version))
}
fn confirm(c: &mut Canvas, p: &Panel, row: Rect, intent: Intent) {
    title(c, row, says::close_question());
    let after = lines(c, below(row, 52.), says::close_loses(), 32.);
    let next = if intent == Intent::Remove { says::then_removal() } else { says::copy_first() };
    let foot = lines(c, after, next, 58.);
    let proceed = button_width(c, says::close_and_continue(), 192.);
    nav(c, p, Rect { w: proceed, ..foot }, Nav::Proceed, says::close_and_continue());
    let cancel = button_width(c, words::cancel(), 98.);
    nav(c, p, Rect { x: row.x + proceed + 14., w: cancel, ..foot }, Nav::Back, words::cancel());
}
fn report(c: &mut Canvas, p: &Panel, row: Rect, e: &Entry, category: Category) {
    let heading = back(c, p, row);
    title(c, heading, says::report_title());
    let m = &e.package;
    line(c, below(row, 46.), joined(Theirs::name(&m.name), Theirs::release(&m.version)));
    line(c, below(row, 74.), Theirs::address(&m.repository));
    let mut x = row.x;
    for (choice, name) in
        [(Category::Bug, says::bug()), (Category::Listing, says::listing()), (Category::Security, says::security())]
    {
        let w = button_width(c, name.clone(), 112.);
        nav(c, p, Rect { x, w, ..below(row, 122.) }, Nav::Report(choice), name);
        x += w + 8.;
    }
    let (copy, button) = if category == Category::Security {
        (says::report_private(), says::open_advisory())
    } else {
        (says::report_public(), says::open_issue())
    };
    let after = lines(c, below(row, 172.), copy, 28.);
    let after = lines(c, after, says::report_help(), 28.);
    line(c, after, Theirs::address("github.com/yori-project/plugins"));
    let w = button_width(c, button.clone(), 235.);
    nav(c, p, Rect { w, ..below(after, 48.) }, Nav::Browser, button);
}
