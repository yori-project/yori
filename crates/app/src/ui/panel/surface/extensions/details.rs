//! One extension's page: its name and what can be done with it, its
//! screenshots, then everything there is to read, down the page.
use super::{reader::Reader, *};
use crate::panel::package::Approval;

/// A button's text is this far from both its ends.
const BUTTON_PAD: f32 = 11.;
const BUTTON_GAP: f32 = 8.;

/// The page from `area`'s top; where it ends.
pub(super) fn draw(c: &mut Canvas, p: &Panel, area: Rect, view: Rect, e: &Entry) -> f32 {
    let buttons = buttons(c, p, e);
    let mut top = masthead(c, p, Rect { h: 34., ..area }, e, &buttons);
    if let Some(listing) = &e.listing {
        top = below(screenshots::strip(c, p, below(top, 12.), &listing.images), 8.);
    }
    let mut reader = Reader::new(top, view);
    copy(c, &mut reader, e);
    reader.bottom() + 24.
}

/// The ←, the name and its pins, who made it, and the `buttons`: beside the
/// name where they fit, else under it.
pub(super) fn masthead(c: &mut Canvas, p: &Panel, row: Rect, e: &Entry, buttons: &[Button]) -> Rect {
    let name = back(c, p, row);
    let pins = pins::of(c, e);
    let after = name.x + c.measure(title_type(c), &e.package.name) + 12.;
    title(c, name, &e.package.name);
    let beside = after + pins.width <= row.right();
    let pinned = if beside { Rect { x: after, ..row } } else { below(name, 30.) };
    pins.draw(c, pinned);
    let approval = e.package.approval;
    if fixture() && !approval.permitted() {
        let label = Rect { w: pins.width, ..pinned };
        c.s.hit_area(label, Target::Panel(p.generation, Hit::Background), approval.label());
    }
    let mut end = origin(c, below(pinned, 38.), row, e);
    if !approval.permitted() && approval != Approval::Blocked {
        line(c, end, approval.label());
        end = below(end, 24.);
    }
    if buttons.is_empty() {
        return end;
    }
    let width = buttons.iter().map(|b| b.width + BUTTON_GAP).sum::<f32>() - BUTTON_GAP;
    if beside && after + pins.width + 24. + width <= row.right() {
        place(c, p, right(row, width), buttons.iter().rev());
        return end;
    }
    below(place(c, p, below(end, 10.), buttons.iter()), 44.)
}

/// Who published it, its version and its repository, over two lines where
/// one is too short; the row after.
fn origin(c: &mut Canvas, at: Rect, row: Rect, e: &Entry) -> Rect {
    let at = Rect { x: row.x, w: row.w, h: 24., ..at };
    let release = format!("{}   ·   {}", e.publisher(), e.package.version);
    let whole = format!("{release}   ·   {}", e.package.repository);
    let set = Type { face: Face::Ui, size: c.look.ui_size, colour: c.ui().secondary };
    if c.measure(set, &whole) <= at.w {
        line(c, at, &whole);
        return below(at, 24.);
    }
    line(c, at, &release);
    line(c, below(at, 22.), &e.package.repository);
    below(at, 46.)
}

pub(super) struct Button {
    action: Nav,
    label: &'static str,
    width: f32,
}

/// What can be done with this release, the main action first.
fn buttons(c: &mut Canvas, p: &Panel, e: &Entry) -> Vec<Button> {
    let set = Type { face: Face::UiMedium, size: c.look.ui_size, colour: c.ui().text };
    actions(p, e)
        .into_iter()
        .map(|(action, label)| Button { action, label, width: c.measure(set, label).ceil() + 2. * BUTTON_PAD })
        .collect()
}

fn actions(p: &Panel, e: &Entry) -> Vec<(Nav, &'static str)> {
    let b = &p.browser;
    let installed = b.catalog.installed.iter().any(|old| old.package.fingerprint == e.package.fingerprint);
    let mut actions = vec![];
    if e.package.approval.permitted() {
        let review = if installed {
            "Review & open"
        } else if b.update(e) {
            "Review update"
        } else {
            "Review release"
        };
        actions.push((Nav::Begin(Intent::Review), review));
    }
    if installed && b.tab == Tab::Installed {
        actions.push((Nav::Begin(Intent::Latest), "Check latest"));
    }
    if installed {
        actions.push((Nav::Begin(Intent::Remove), "Remove"));
    }
    actions.push((Nav::Report(Category::Bug), "Report"));
    actions
}

/// The buttons from the left of `row`, on to a new row where one doesn't
/// fit; the last row.
fn place<'b>(c: &mut Canvas, p: &Panel, row: Rect, buttons: impl Iterator<Item = &'b Button>) -> Rect {
    let mut at = Rect { h: 34., ..row };
    for button in buttons {
        if at.x > row.x && at.x + button.width > row.right() + 0.5 {
            at = Rect { x: row.x, y: at.y + 42., ..at };
        }
        nav(c, p, Rect { w: button.width, ..at }, button.action, button.label);
        at.x += button.width + BUTTON_GAP;
    }
    Rect { x: row.x, ..at }
}

fn copy(c: &mut Canvas, reader: &mut Reader, e: &Entry) {
    reader.publisher(c, e.description());
    reader.section(c, "Optional permissions");
    if e.package.scopes.is_empty() {
        reader.publisher(c, "No access requested");
    }
    for scope in &e.package.scopes {
        reader.item(c, "•", scope.label());
    }
    let Some(listing) = &e.listing else {
        reader.publisher(c, "No reviewed README for this exact release.");
        return;
    };
    reader.section(c, "Release notes");
    reader.publisher(c, &listing.notes);
    reader.section(c, "README");
    reader.publisher(c, &listing.readme);
}
