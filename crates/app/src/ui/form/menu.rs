//! The narrow settings tab's section button and its menu (the
//! `SettingsNarrow` board): the button the card's colour, the section's
//! glyph, its name and a chevron, turned up and ringed in the accent while
//! its menu is open, and ringed outside in the accent while it has the
//! keys; the menu the menus' card under it, a row a section with its
//! glyph, the one shown in the accent with a tick, the keys' row lifted and
//! ringed in the text colour.
//! While it is open a click outside it only closes it, as the app's other
//! menus do. What a click or a key does is the model's (`section_menu`).

use super::controls::{Style, text};
use super::section_icon;
use crate::language::messages::settings;
use crate::model::layout::Rect;
use crate::model::theme::{Rgba, UiColours};
use crate::model::workspace::{Section, SectionMenu, SectionMenuHit, Workspace};
use crate::ui::menu_look::{self, Lit, ROW_RADIUS};
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::text::{Face, Fonts};

/// The button's height, and its corners.
pub(super) const BUTTON: f32 = 44.0;
const BUTTON_RADIUS: f32 = 12.0;
/// From the button's (and a row's) left to its glyph, and from its right
/// to its chevron's middle.
const GLYPH_IN: f32 = 12.0;
const CHEVRON_IN: f32 = 21.0;
/// The focus ring: its width, and how far outside the button it is.
const RING: f32 = 2.0;
const RING_OUT: f32 = 2.0;
/// The menu: below the button, inside its card, a row, between rows.
const MENU_GAP: f32 = 6.0;
const MENU_PAD: f32 = 6.0;
const MENU_ROW: f32 = 44.0;
const ROW_GAP: f32 = 2.0;
/// From a row's right to its tick's middle.
const TICK_IN: f32 = 19.0;

/// The button at `button`, and its menu under it while open.
pub(super) fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, button: Rect) {
    let menu = w.section_menu();
    let mut pen = Pen { s, fonts, w, look };
    pen.button(button, menu);
    if let SectionMenu::Open { active } = menu {
        pen.menu(button, active);
    }
}

/// What the button and its menu are drawn with.
struct Pen<'s, 'f, 'a> {
    s: &'s mut Scene,
    fonts: &'f mut Fonts,
    w: &'a Workspace,
    look: &'a Look<'a>,
}

impl Pen<'_, '_, '_> {
    /// The section button: the section's name, a chevron, and its rings.
    fn button(&mut self, button: Rect, menu: SectionMenu) {
        let ui = &self.look.theme.ui;
        let open = matches!(menu, SectionMenu::Open { .. });
        if menu == SectionMenu::Button {
            let out = RING + RING_OUT;
            let ring = Rect::new(button.x - out, button.y - out, button.w + 2.0 * out, button.h + 2.0 * out);
            self.s.boxed(ring, Rgba::default(), ui.accent, RING, BUTTON_RADIUS + out);
        }
        let hovered = self.look.hover.as_ref() == Some(&Target::SettingsMenu(SectionMenuHit::Button));
        let fill = over(ui.text.with_alpha(if hovered { 0.06 } else { 0.035 }), ui.pane);
        if open {
            self.s.boxed(button, fill, ui.accent, 1.0, BUTTON_RADIUS);
        } else {
            self.s.rect(button, fill, BUTTON_RADIUS);
        }
        let name = self.w.settings_section.name();
        let style = Style { face: Face::UiSemibold, size: self.look.ui_size, colour: ui.text };
        section_icon::draw(self.s, self.w.settings_section.icon(), button.x + GLYPH_IN, button, ui.muted);
        let room = (button.w - GLYPH_IN - section_icon::NAME_IN - 2.0 * CHEVRON_IN).max(0.0);
        let words = self.fonts.fit_shown(style.face, style.size, self.look.show(name), room);
        let at = Rect::new(button.x + GLYPH_IN + section_icon::NAME_IN, button.y, 0.0, button.h);
        text(self.s, self.fonts, at, style, words);
        chevron(self.s, ui, (button.right() - CHEVRON_IN, button.y + button.h / 2.0), open);
        self.button_hit(button);
    }

    /// The button's place to click, named for the section it shows.
    fn button_hit(&mut self, button: Rect) {
        let label = self.look.show(settings::section_button(self.w.settings_section.name()));
        self.s.hit_area(button, Target::SettingsMenu(SectionMenuHit::Button), label);
    }

    /// The open menu under `button`: a row for each section, the keys on
    /// `active`'s; everywhere else closes it.
    fn menu(&mut self, button: Rect, active: Section) {
        let (ww, wh) = self.s.size;
        self.s.hit_area(Rect::new(0.0, 0.0, ww, wh), Target::SettingsMenu(SectionMenuHit::Outside), "");
        // The button stays clickable, to close the menu.
        self.button_hit(button);
        let n = Section::ALL.len() as f32;
        let height = 2.0 * MENU_PAD + n * MENU_ROW + (n - 1.0) * ROW_GAP;
        let top = (button.bottom() + MENU_GAP).min(wh - height - MENU_PAD).max(0.);
        let card = Rect::new(button.x, top, button.w, height);
        menu_look::card(self.s, &self.look.theme.ui, card);
        self.s.hit_area(card, Target::SettingsMenu(SectionMenuHit::Card), "");
        for (i, section) in Section::ALL.iter().copied().enumerate() {
            let y = card.y + MENU_PAD + i as f32 * (MENU_ROW + ROW_GAP);
            let row = Rect::new(card.x + MENU_PAD, y, card.w - 2.0 * MENU_PAD, MENU_ROW);
            self.row(row, section, section == active);
        }
    }

    /// One section's row of the menu: in the accent with a tick while
    /// shown; lifted and ringed while the keys are on it, lifted under the
    /// pointer.
    fn row(&mut self, row: Rect, section: Section, keys: bool) {
        let ui = &self.look.theme.ui;
        let target = Target::SettingsMenu(SectionMenuHit::Row(section));
        let shown = section == self.w.settings_section;
        if shown {
            self.s.rect(row, ui.accent, ROW_RADIUS);
        } else {
            menu_look::row(self.s, ui, row, Lit::of(keys, self.look.hover.as_ref() == Some(&target)));
        }
        if keys {
            self.s.boxed(row, Rgba::default(), ui.text, RING, ROW_RADIUS);
        }
        let colour = if shown { ui.text_on_accent } else { ui.text };
        let glyph = if shown { ui.text_on_accent } else { ui.label };
        section_icon::draw(self.s, section.icon(), row.x + GLYPH_IN, row, glyph);
        let style = Style { face: Face::UiMedium, size: self.look.ui_size, colour };
        let at = Rect::new(row.x + GLYPH_IN + section_icon::NAME_IN, row.y, 0.0, row.h);
        text(self.s, self.fonts, at, style, self.look.show(section.name()));
        if shown {
            tick(self.s, (row.right() - TICK_IN, row.y + row.h / 2.0), colour);
        }
        self.s.hit_area(row, target, self.look.show(settings::section(section.name())));
    }
}

/// A chevron centred on `at`: down, or up while the menu is open.
fn chevron(s: &mut Scene, ui: &UiColours, (cx, cy): (f32, f32), up: bool) {
    let tip = if up { -2.5 } else { 2.5 };
    s.line((cx - 5.0, cy - tip), (cx, cy + tip), crate::ui::files::STROKE, ui.muted);
    s.line((cx, cy + tip), (cx + 5.0, cy - tip), crate::ui::files::STROKE, ui.muted);
}

/// A tick centred on `at`, in `colour`.
fn tick(s: &mut Scene, (cx, cy): (f32, f32), colour: Rgba) {
    s.line((cx - 5.0, cy), (cx - 1.5, cy + 3.5), crate::ui::files::STROKE, colour);
    s.line((cx - 1.5, cy + 3.5), (cx + 5.0, cy - 3.5), crate::ui::files::STROKE, colour);
}
