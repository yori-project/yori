//! The settings tab, in its pane: "Settings" and where the
//! file is at the top, then, where the pane is wide enough, the sections
//! at the left (the chosen one the accent's pill) and the chosen section
//! at the right, centred; narrower, a button naming the section that opens
//! a menu of them (`menu`, the `SettingsNarrow` board) and the section
//! under it, the pane's width. A section is a card of rows, one a setting
//! (`sections`), or Machines ([`super::machines`]). Choosing writes
//! `settings.toml` (on the config thread); the form shows the values that
//! apply, which change once the file has (so "saved" is only ever said
//! after it was). A section taller than the pane scrolls under the top.

mod card;
pub(super) mod controls;
mod menu;
mod section_icon;
mod sections;

use super::scene::{Item, Look, Scene, Target};
use super::text::{Face, Fonts};
use crate::language::messages::commands;
use crate::language::messages::settings;
use crate::language::{Said, Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::settings::Settings;
use crate::model::settings_width::{NARROW_SIDE_PAD, SECTIONS_COLUMN, SECTIONS_GAP, SettingsWidth, WIDE_SIDE_PAD};
use crate::model::workspace::{Section, Workspace};
pub use card::RowDrawn;
use controls::{Style, text};

/// What the form shows besides the settings themselves.
#[derive(Clone)]
pub struct Form<'a> {
    /// The settings that apply.
    pub settings: &'a Settings,
    /// The themes there are, `(id, name)`.
    pub themes: &'a [(String, String)],
    /// How the last change to `file` went; `None` while one is being
    /// written.
    pub status: Option<&'a SaveOutcome>,
    /// A change is being written.
    pub saving: bool,
    /// The terminal font being typed, while the field has the keyboard.
    pub editing: Option<&'a str>,
    /// The file the section shown is kept in, as the person would write it.
    pub file: &'a str,
    /// What's wrong in the person's files.
    pub problems: &'a [Said],
    /// The catalog's agents, `(id, name)`, in its order: the favourite
    /// agent's choices.
    pub agents: Vec<(String, String)>,
    /// The voices Echo may read in, `(identifier, name)`: none where the
    /// app has no voice, and then no row.
    pub voices: &'a [(String, String)],
    /// What is dragged in Settings → Quick actions.
    pub(super) quick_drag: Option<&'a super::quick_actions_settings::QuickDrag>,
}

/// How writing a setting to `settings.toml`, or a change to
/// `snippets.toml`, went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    /// It is in the file.
    Saved,
    /// It couldn't be written, and why.
    NotSaved(Said),
}

impl SaveOutcome {
    /// `written`, as the page says it.
    pub fn of(written: &Result<(), Said>) -> SaveOutcome {
        match written {
            Ok(()) => SaveOutcome::Saved,
            Err(why) => SaveOutcome::NotSaved(settings::not_saved(why.clone()).into()),
        }
    }
}

/// Navigation and editing within Settings.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Show this section.
    Show(Section),
    /// A control of the layout editor.
    Layout(super::layout_editor::Hit),
}

/// A setting's new value, from a click.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    /// A word (`dark`, `bar`, `left`).
    Word(String),
    /// On or off.
    Switch(bool),
    /// A size, by a step from what it is.
    Step(f32),
}

/// The page's padding at its top, wide and narrow.
const WIDE_TOP: f32 = 28.0;
const NARROW_TOP: f32 = 20.0;
/// Between the header and the sections, wide; between the header, the
/// section button and the section, narrow.
const WIDE_GAP: f32 = 24.0;
const NARROW_GAP: f32 = 16.0;
/// A section's row in the sections' column, and from its left to its glyph.
const NAV_ROW: f32 = 36.0;
const NAV_IN: f32 = 12.0;
/// The widest the chosen section's column grows.
const CONTENT_MOST: f32 = 780.0;
/// A line of the header's and a section's small words.
const LINE: f32 = 18.0;
/// Between what a section holds and its card.
const ABOUT_GAP: f32 = 14.0;
/// What shows above and under a caret scrolled into view.
const REVEALED: f32 = 40.0;

/// How far the settings tab's section is scrolled, as drawn: held within
/// what there is (`view` of `total` logical pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppScroll {
    /// The offset drawn.
    pub scroll: f32,
    /// How tall the section's view is.
    pub view: f32,
    /// How tall all of it is.
    pub total: f32,
}

/// The settings page, in the settings tab's pane at `rect`.
pub fn draw(s: &mut Scene, w: &Workspace, form: &Form, look: &Look, fonts: &mut Fonts, rect: Rect, focused: bool) {
    s.pane_card(look, rect, focused);
    s.unnamed_area(rect, Target::SettingsPage);
    let page = sections::Page { w, form, look, width: SettingsWidth::of(rect.w) };
    match page.width {
        SettingsWidth::Wide => wide(s, page, fonts, rect),
        SettingsWidth::Narrow => narrow(s, page, fonts, rect),
    }
}

/// The sections at the left, the chosen one beside them, centred.
fn wide(s: &mut Scene, page: sections::Page, fonts: &mut Fonts, rect: Rect) {
    let inner = centred(rect.inset(WIDE_TOP, WIDE_SIDE_PAD, 0.0, WIDE_SIDE_PAD));
    let top = header(s, page.form, page.look, fonts, inner) + WIDE_GAP;
    nav(s, page.w, page.look, fonts, Rect::new(inner.x, top, SECTIONS_COLUMN, inner.bottom() - top));
    let x = inner.x + SECTIONS_COLUMN + SECTIONS_GAP;
    let column = Rect::new(x, top, (inner.right() - x).clamp(0.0, CONTENT_MOST), inner.bottom() - top);
    let below = if names_itself(page.w) { top } else { heading(s, page.w, page.look, fonts, column) };
    section(s, page, fonts, rect, Rect { y: below, ..column });
}

/// The section button at the top, the chosen section under it, the
/// pane's width; the button's menu over it while open.
fn narrow(s: &mut Scene, page: sections::Page, fonts: &mut Fonts, rect: Rect) {
    let inner = rect.inset(NARROW_TOP, NARROW_SIDE_PAD, 0.0, NARROW_SIDE_PAD);
    let top = header(s, page.form, page.look, fonts, inner) + NARROW_GAP;
    let button = Rect::new(inner.x, top, inner.w, menu::BUTTON);
    let mut below = button.bottom() + NARROW_GAP;
    // The button names the section; what it holds stays (none for
    // Machines, as the board draws it).
    if page.w.settings_section != Section::Machines && !names_itself(page.w) {
        below = about(s, page.w, page.look, fonts, Rect::new(inner.x, below, inner.w, 0.0)) + ABOUT_GAP;
    }
    section(s, page, fonts, rect, Rect::new(inner.x, below, inner.w, 0.0));
    menu::draw(s, page.w, page.look, fonts, button);
}

/// Whether what the section shows has its own title, so the section's
/// name and words stay out of the way: an open extension's page.
fn names_itself(w: &Workspace) -> bool {
    let panel = &w.win().panel;
    w.settings_section == Section::Extensions && (panel.setting_up() || panel.browser.selected().is_some())
}

/// The chosen section from `column`'s top, scrolled under what is above
/// it in the pane at `rect`.
fn section(s: &mut Scene, page: sections::Page, fonts: &mut Fonts, rect: Rect, column: Rect) {
    let area = Rect::new(rect.x + 1.0, column.y, rect.w - 2.0, (rect.bottom() - 1.0 - column.y).max(0.0));
    if page.w.settings_section == Section::Machines {
        let ink = super::machines::Ink { s, w: page.w, look: page.look, fonts };
        super::machines::draw(ink, area, column.x, column.w);
        return;
    }
    if page.w.settings_section == Section::Extensions && page.w.win().panel.setting_up() {
        s.trusted(area, |s| {
            s.unnamed_area(area, Target::SettingsPage);
            rows(s, fonts, page, area, column);
        });
    } else {
        rows(s, fonts, page, area, column);
    }
}

/// The page's whole width, the sections' column and the widest section,
/// centred in `inner` where it is wider; else all of `inner`.
fn centred(inner: Rect) -> Rect {
    let page = SECTIONS_COLUMN + SECTIONS_GAP + CONTENT_MOST;
    let x = inner.x + ((inner.w - page) / 2.0).max(0.0);
    Rect::new(x, inner.y, inner.w.min(page), inner.h)
}

/// "Settings", where the file is (over as many lines as it needs), and
/// whether the last change was saved, across the top of `inner`; where
/// they end.
fn header(s: &mut Scene, form: &Form, look: &Look, fonts: &mut Fonts, inner: Rect) -> f32 {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let small = base * 12.5 / 13.0;
    let title = (base * 24.0 / 13.0).round();
    text(
        s,
        fonts,
        Rect::new(inner.x, inner.y, 0.0, 30.0),
        Style { face: Face::UiSemibold, size: title, colour: ui.text },
        look.show(commands::settings()),
    );
    save_status(s, form, look, fonts, inner);
    let quiet = Style { face: Face::Ui, size: small, colour: ui.label };
    let file = look.show(settings::file(Theirs::path(form.file)));
    let mut y = lines(s, fonts, Rect::new(inner.x, inner.y + 34.0, inner.w, 0.0), quiet, &file);
    // What's wrong in the files, a line each (the first few).
    for problem in form.problems.iter().take(4) {
        let line = fonts.fit_shown(Face::Ui, small, look.languages.show(problem), inner.w);
        text(
            s,
            fonts,
            Rect::new(inner.x, y + 4.0, 0.0, LINE),
            Style { face: Face::Ui, size: small, colour: ui.needs_you_text },
            line,
        );
        y += 22.0;
    }
    y
}

pub(super) fn save_status(s: &mut Scene, form: &Form, look: &Look, fonts: &mut Fonts, inner: Rect) {
    let ui = &look.theme.ui;
    let small = look.ui_size * 12.5 / 13.0;
    let (status, colour) = match (form.saving, form.status) {
        (true, _) => (Some(settings::saving().into()), ui.label),
        (false, Some(SaveOutcome::Saved)) => (Some(settings::saved().into()), ui.running),
        (false, Some(SaveOutcome::NotSaved(why))) => (Some(why.clone()), ui.needs_you_text),
        (false, None) => (None, ui.label),
    };
    if let Some(status) = status {
        let status = fonts.fit_shown(Face::UiMedium, small, look.show(status), inner.w * 0.5);
        let w = fonts.measure(Face::UiMedium, small, status.text());
        text(
            s,
            fonts,
            Rect::new(inner.right() - w, inner.y, 0.0, 30.0),
            Style { face: Face::UiMedium, size: small, colour },
            status,
        );
    }
}

/// `t` in `style` over as many lines as `at`'s width needs, from its top;
/// where they end.
fn lines(s: &mut Scene, fonts: &mut Fonts, at: Rect, style: Style, t: &Shown) -> f32 {
    let mut y = at.y;
    for line in fonts.wrap(style.face, style.size, t, at.w) {
        text(s, fonts, Rect::new(at.x, y, 0.0, LINE), style, line);
        y += LINE;
    }
    y
}

/// The sections, one row each in `column`, its glyph before its name, the
/// chosen one the accent's pill (as the sidebar's current row).
fn nav(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, column: Rect) {
    let ui = &look.theme.ui;
    let size = look.ui_size;
    for (i, section) in Section::ALL.iter().copied().enumerate() {
        let r = Rect::new(column.x, column.y + i as f32 * (NAV_ROW + 2.0), column.w, NAV_ROW);
        let target = Target::SettingsAction(Action::Show(section));
        let on = w.settings_section == section;
        if on {
            s.rect(r, ui.accent, super::row_look::RADIUS);
        } else if look.hover.as_ref() == Some(&target) {
            s.rect(r, ui.selected, super::row_look::RADIUS);
        }
        let colour = if on { ui.text_on_accent } else { ui.secondary };
        let glyph = if on { ui.text_on_accent } else { ui.label };
        section_icon::draw(s, section.icon(), r.x + NAV_IN, r, glyph);
        text(
            s,
            fonts,
            Rect::new(r.x + NAV_IN + section_icon::NAME_IN, r.y, 0.0, r.h),
            Style { face: Face::UiMedium, size, colour },
            look.show(section.name()),
        );
        s.hit_area(r, target, look.show(settings::section(section.name())));
    }
}

/// The chosen section's name and what it holds, at the top of `column`;
/// where its card goes.
fn heading(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, column: Rect) -> f32 {
    let ui = &look.theme.ui;
    let size = (look.ui_size * 18.0 / 13.0).round();
    text(
        s,
        fonts,
        Rect::new(column.x, column.y - 4.0, 0.0, 26.0),
        Style { face: Face::UiSemibold, size, colour: ui.text },
        look.show(w.settings_section.name()),
    );
    about(s, w, look, fonts, Rect { y: column.y + 22.0, ..column }) + ABOUT_GAP
}

/// What the chosen section holds, from `at`'s top, over as many lines as
/// its width needs; where it ends.
fn about(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, at: Rect) -> f32 {
    let style = Style { face: Face::Ui, size: look.ui_size * 12.5 / 13.0, colour: look.theme.ui.label };
    lines(s, fonts, at, style, &look.show(w.settings_section.about()))
}

/// The chosen section's rows in `column`, from its top: where they end.
fn section_rows(s: &mut Scene, fonts: &mut Fonts, page: sections::Page, column: Rect) -> f32 {
    if page.w.settings_section == Section::Layouts {
        let mut canvas = super::canvas::Canvas { s, look: page.look, fonts };
        return super::layout_editor::draw(&mut canvas, page.w, column);
    }
    if page.w.settings_section == Section::Snippets {
        let mut canvas = super::canvas::Canvas { s, look: page.look, fonts };
        return super::snippets::draw(&mut canvas, page.w, column);
    }
    sections::draw(s, fonts, page, column)
}

/// Settings → Quick actions in `view`.
fn quick_page<'a>(page: sections::Page<'a>, view: Rect) -> super::quick_actions_settings::Page<'a> {
    super::quick_actions_settings::Page { w: page.w, drag: page.form.quick_drag, view }
}

pub(super) fn layout_rows(c: &mut super::canvas::Canvas, w: &Workspace, form: &Form, view: Rect) {
    let page = sections::Page { w, form, look: c.look, width: SettingsWidth::of(view.w) };
    rows(c.s, c.fonts, page, view, view);
}

/// The chosen section's rows, scrolled in `view`: their height measured
/// first (drawn where nothing shows), the offset held within what there
/// is, only what's in view clickable. `column` is where they go.
fn rows(s: &mut Scene, fonts: &mut Fonts, page: sections::Page, view: Rect, column: Rect) {
    let mut measured = Scene { layout_sheet: s.layout_sheet, ..Scene::default() };
    let total = match page.w.settings_section {
        Section::Extensions => {
            let mut canvas = super::canvas::Canvas { s: &mut measured, look: page.look, fonts };
            super::panel::extensions::height(&mut canvas, &page.w.win().panel, column, view)
        }
        Section::QuickActions => {
            let mut canvas = super::canvas::Canvas { s: &mut measured, look: page.look, fonts };
            super::quick_actions_settings::height(&mut canvas, quick_page(page, view), column)
        }
        _ => section_rows(&mut measured, fonts, page, column) - column.y + 16.0,
    };
    let reveal = page.w.snippets.draft.as_ref().filter(|d| d.reveal).and(measured.cursor);
    let wanted = match reveal {
        // The caret, with what is just above and under it.
        Some(caret) => {
            let (top, bottom) = (caret.y - column.y - REVEALED, caret.bottom() - column.y + REVEALED);
            page.w.settings_scroll.max(bottom - view.h).min(top)
        }
        None => page.w.settings_scroll,
    };
    let scroll = wanted.min((total - view.h).max(0.0)).max(0.0);
    s.app_settings = Some(AppScroll { scroll, view: view.h, total });
    s.items.push(Item::Clip(Some(view)));
    let hits_from = s.hits.len();
    let content = Rect { y: view.y - scroll, h: total, ..column };
    match page.w.settings_section {
        Section::Extensions => {
            let mut canvas = super::canvas::Canvas { s, look: page.look, fonts };
            super::panel::extensions::draw(&mut canvas, &page.w.win().panel, content, view);
        }
        Section::QuickActions => {
            let mut canvas = super::canvas::Canvas { s, look: page.look, fonts };
            super::quick_actions_settings::draw(&mut canvas, quick_page(page, view), content);
        }
        _ => {
            section_rows(s, fonts, page, content);
        }
    }
    s.items.push(Item::Clip(None));
    for hit in &mut s.hits[hits_from..] {
        let top = hit.rect.y.max(view.y);
        let bottom = hit.rect.bottom().min(view.bottom());
        hit.rect.h = (bottom - top).max(0.0);
        hit.rect.y = top;
    }
}
