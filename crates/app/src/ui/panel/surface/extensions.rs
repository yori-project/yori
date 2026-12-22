//! Host navigation and trusted actions stay outside publisher content.
use super::*;
use crate::panel::{
    browser::{Category, Entry, Intent, Nav, Tab},
    package::Approval,
};
mod details;
pub(super) fn draw(c: &mut Canvas, p: &Panel) {
    let (w, h) = c.s.size;
    c.s.cursor = None;
    let page = Rect::new(0., 38., w, h - 38.);
    c.s.rect(page, c.ui().dialog, 0.);
    c.s.hit_area(page, Target::Panel(p.generation, Hit::Background), "");
    let width = (w - 40.).min(1020.);
    let row = Rect::new((w - width) / 2., if h < 540. { 48. } else { 78. }, width, 34.);
    let b = &p.browser;
    if b.loading.is_some() {
        title(c, row, "Loading extensions…");
        nav(c, p, right(row, 100.), Nav::Exit, "Close");
    } else if let Some(intent) = b.confirm {
        confirm(c, p, row, intent)
    } else if let Some(entry) = b.selected() {
        if let Some(category) = b.report { report(c, p, row, entry, category) } else { details::draw(c, p, row, entry) }
    } else {
        list(c, p, row)
    }
}
fn title(c: &mut Canvas, r: Rect, text: &str) {
    c.fitted(r, Type { face: Face::UiSemibold, size: c.look.ui_size + 9., colour: c.ui().text }, text);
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
    let hit = Hit::Browse(action);
    let ui = c.ui();
    let target = Target::Panel(p.generation, hit);
    let primary = matches!(action, Nav::Begin(Intent::Review) | Nav::Proceed | Nav::Browser);
    let active = matches!(action,Nav::Tab(t) if t==p.browser.tab)
        || matches!(action,Nav::Report(t) if Some(t)==p.browser.report);
    let hover = c.look.hover.as_ref() == Some(&target);
    let fill = if primary {
        ui.accent
    } else if active || hover {
        ui.selected
    } else {
        ui.pane
    };
    let colour = if primary {
        ui.text_on_accent
    } else if active {
        ui.accent
    } else {
        ui.text
    };
    let outline = if p.browser.focus == Some(hit) { ui.focus } else { fill };
    c.s.boxed(r, fill, outline, 2., 7.);
    c.fitted(
        Rect { x: r.x + 10., w: r.w - 20., ..r },
        Type { face: Face::UiMedium, size: c.look.ui_size, colour },
        label,
    );
    c.s.hit_area(r, target, label);
}
fn list(c: &mut Canvas, p: &Panel, row: Rect) {
    let b = &p.browser;
    title(c, row, "Extensions");
    nav(c, p, right(row, 80.), Nav::Exit, "Close");
    nav(c, p, Rect { x: row.right() - 178., w: 90., ..row }, Nav::Refresh, "Refresh");
    let menu = below(row, 46.);
    let mut x = row.x;
    for (tab, name) in [(Tab::Discover, "Discover"), (Tab::Installed, "Installed"), (Tab::Updates, "Updates")] {
        nav(c, p, Rect { x, w: 102., ..menu }, Nav::Tab(tab), name);
        x += 110.;
    }
    nav(c, p, right(menu, 150.), Nav::Begin(Intent::Url), "Install from URL");
    let field = below(menu, 46.);
    let space = if b.query.is_empty() { 0. } else { 128. };
    editor(c, p, Rect { w: field.w - space, ..field }, Field::Search, ("Search extensions", &b.query, false));
    if space > 0. {
        nav(c, p, right(field, 120.), Nav::Clear, "Clear search")
    }
    let status = below(field, 38.);
    line(c, status, b.catalog.status);
    let top = below(status, 40.);
    let count = b.rows().count();
    let height = if c.s.size.1 < 530. { 94. } else { 118. };
    let size = (((c.s.size.1 - top.y - 50.) / height) as usize).max(1);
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
        pager(c, p, Rect { y: c.s.size.1 - 44., ..row }, page, count.div_ceil(size));
    }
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
    let action = |i| if p.browser.detail.is_some() { Nav::Section(i) } else { Nav::Page(i) };
    line(c, row, &format!("{} / {pages}", index + 1));
    if index > 0 {
        nav(c, p, Rect { x: row.right() - 218., w: 112., ..row }, action(index - 1), "Previous")
    }
    if index + 1 < pages {
        nav(c, p, right(row, 98.), action(index + 1), "Next")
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
    c.s.boxed(r, ui.pane, edge, 1., 10.);
    let row = Rect::new(r.x + 18., r.y + (r.h - 76.) / 2., r.w - 36., 24.);
    let m = &entry.package;
    c.fitted(
        Rect { w: row.w - 240., ..row },
        Type { face: Face::UiSemibold, size: c.look.ui_size + 4., colour: ui.text },
        &m.name,
    );
    badge(c, right(row, 230.), entry);
    line(c, below(row, 26.), entry.description());
    line(c, below(row, 51.), &format!("{}   ·   {}   ·   {}", entry.publisher(), m.version, m.repository));
    c.s.hit_area(r, target, &m.name);
}
fn badge(c: &mut Canvas, r: Rect, e: &Entry) {
    let status = match e.package.approval {
        Approval::Blocked => "Blocked release",
        Approval::Approved | Approval::Offline(true) => "Approved",
        Approval::Unlisted | Approval::Offline(false) => "Unapproved",
        other => other.label(),
    };
    let label = format!("{}   ·   {status}", e.provenance());
    let colour = if e.package.approval.permitted() { c.ui().accent } else { c.ui().needs_you_text };
    c.fitted(r, Type { face: Face::UiMedium, size: c.look.ui_size, colour }, &label);
}
fn confirm(c: &mut Canvas, p: &Panel, row: Rect, intent: Intent) {
    title(c, row, "Close the current panel?");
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
    title(c, row, "Report an extension");
    nav(c, p, right(row, 96.), Nav::Back, "Back");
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
