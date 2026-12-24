//! A section's card of rows: each row a setting's name and what it does,
//! wrapped into the room its control leaves beside them, or, where that is
//! under [`WORDS_LEAST`] (the board's `flex: 1 1 180px`), over the card's
//! width with the control under them, at the left. So a setting's words
//! are drawn whole at any width; one line of them keeps the row [`ROW`].

use super::controls::{CONTROL, Extent, Place, Style, text};
use super::sections::Page;
use crate::language::{Said, Shown};
use crate::model::layout::Rect;
use crate::model::settings_width::SettingsWidth;
use crate::model::theme::Rgba;
use crate::ui::scene::{Item, Scene, over};
use crate::ui::text::{Face, Fonts};

/// A row whose words take one line.
const ROW: f32 = 62.0;
/// From a row's top to its name, and to what it does under it.
const NAME_TOP: f32 = 11.0;
const HELP_TOP: f32 = 31.0;
/// The line a row's name is on.
const NAME_LINE: f32 = 20.0;
/// A line of what a row does.
const LINE: f32 = 18.0;
/// The least room a row's words take beside its control.
const WORDS_LEAST: f32 = 180.0;
/// An icon before a row's name, and from its left to the name.
const ICON: f32 = 15.0;
const ICON_IN: f32 = 22.0;
/// Between a row's words and a control under them.
const UNDER_GAP: f32 = 10.0;
/// A card's corners.
const CARD_RADIUS: f32 = 14.0;

/// A row as drawn, for `state`: its name and what it does, and the words
/// drawn for each (what it does, a line each), so a check sees none cut.
#[derive(Debug, Clone, PartialEq)]
pub struct RowDrawn {
    /// Its name.
    pub label: String,
    /// What it does.
    pub help: String,
    /// Its name as drawn.
    pub drawn_label: String,
    /// What it does as drawn, a line each.
    pub drawn_help: Vec<String>,
}

/// What every section's rows are drawn with.
pub(super) struct Ctx<'s, 'f, 'a> {
    pub s: &'s mut Scene,
    pub fonts: &'f mut Fonts,
    pub page: Page<'a>,
}

impl Ctx<'_, '_, '_> {
    /// `t` in `style`, in `at`.
    pub fn words(&mut self, at: Rect, style: Style, t: impl Into<Shown>) {
        text(self.s, self.fonts, at, style, t);
    }
}

/// An icon's drawing: its left, its top and its size.
type DrawIcon = fn(&mut Scene, f32, f32, f32, Rgba);

/// A setting's row: its name, after its icon where it has one, what it does
/// (in `tone`, the label colour where none), and the key it sets.
pub(super) struct Row {
    pub label: Said,
    pub help: Said,
    pub key: &'static str,
    pub tone: Option<Rgba>,
    pub icon: Option<DrawIcon>,
}

/// A card of rows being drawn: its background goes under them once their
/// height is known.
pub(super) struct Card {
    column: Rect,
    pad: f32,
    gap: f32,
    y: f32,
    under: usize,
    rows: usize,
}

impl Card {
    /// A card at the top of `column`: the board's padding and gap for the
    /// layout `width`.
    pub fn begin(s: &Scene, column: Rect, width: SettingsWidth) -> Card {
        let (pad, gap) = match width {
            SettingsWidth::Wide => (18.0, 24.0),
            SettingsWidth::Narrow => (16.0, 16.0),
        };
        Card { column, pad, gap, y: column.y, under: s.items.len(), rows: 0 }
    }

    /// Where its rows' words start.
    fn left(&self) -> f32 {
        self.column.x + self.pad
    }

    /// Its rows' width, words and control.
    pub fn inner(&self) -> f32 {
        self.column.w - 2.0 * self.pad
    }

    /// The room a control that wraps may take beside its row's words.
    pub fn room(&self) -> f32 {
        self.inner() * 0.55
    }

    /// Whether a control `w` wide leaves its row's words their least
    /// beside it.
    pub fn fits_beside(&self, w: f32) -> bool {
        self.inner() - w - self.gap >= WORDS_LEAST
    }

    /// The next row: its name and what it does, a line between it and the
    /// one above; where its control of `control`'s size goes, named as the
    /// row is: beside the words, or under them.
    pub fn row(&mut self, c: &mut Ctx, row: Row, control: Extent) -> Place {
        let ui = &c.page.look.theme.ui;
        let (left, width) = (self.left(), self.inner());
        if self.rows > 0 {
            c.s.rect(Rect::new(left, self.y, width, 1.0), ui.divider, 0.0);
        }
        let under = !self.fits_beside(control.w);
        let words = if under { width } else { width - control.w - self.gap };
        let lines = self.words(c, &row, words).max(1) as f32;
        let (control_y, height) = if under {
            let control_y = self.y + HELP_TOP + lines * LINE + UNDER_GAP;
            (control_y, control_y - self.y + control.h + (ROW - CONTROL) / 2.0)
        } else {
            let height = (HELP_TOP + lines * LINE + (ROW - HELP_TOP - LINE)).max(control.h + ROW - CONTROL);
            (self.y + (height - control.h) / 2.0, height)
        };
        self.y += height;
        self.rows += 1;
        let right = if under { left + control.w } else { left + width };
        Place { right, y: control_y, key: row.key, name: row.label, under }
    }

    /// A row's name and what it does, `width` wide from its left, kept
    /// for `state`: how many lines what it does took.
    fn words(&self, c: &mut Ctx, row: &Row, width: f32) -> usize {
        let ui = &c.page.look.theme.ui;
        let base = c.page.look.ui_size;
        let small = base * 12.0 / 13.0;
        let left = self.left();
        let (name, does) = (c.page.look.languages.show(&row.label), c.page.look.languages.show(&row.help));
        let name_in = if row.icon.is_some() { ICON_IN } else { 0.0 };
        if let Some(icon) = row.icon {
            icon(c.s, left, self.y + NAME_TOP + (NAME_LINE - ICON) / 2.0, ICON, ui.text);
        }
        let label = c.fonts.fit_shown(Face::UiSemibold, base, name.clone(), width - name_in);
        let named = Style { face: Face::UiSemibold, size: base, colour: ui.text };
        c.words(Rect::new(left + name_in, self.y + NAME_TOP, width - name_in, NAME_LINE), named, label.clone());
        let help = c.fonts.wrap(Face::Ui, small, &does, width);
        let quiet = Style { face: Face::Ui, size: small, colour: row.tone.unwrap_or(ui.label) };
        for (i, line) in help.iter().enumerate() {
            c.words(Rect::new(left, self.y + HELP_TOP + i as f32 * LINE, width, LINE), quiet, line.clone());
        }
        let lines = help.len();
        let drawn = RowDrawn {
            label: name.text().into(),
            help: does.text().into(),
            drawn_label: label.text().into(),
            drawn_help: help.iter().map(|line| line.text().into()).collect(),
        };
        c.s.settings_rows.push(drawn);
        lines
    }

    /// The card's background under its rows; where it ends.
    pub fn end(self, s: &mut Scene, page: Page) -> f32 {
        let ui = &page.look.theme.ui;
        let rect = Rect::new(self.column.x, self.column.y, self.column.w, self.y - self.column.y);
        let fill = over(ui.text.with_alpha(0.035), ui.pane);
        let card = Item::Rect { rect, fill, border: Rgba::default(), border_width: 0.0, radius: CARD_RADIUS };
        s.items.insert(self.under, card);
        self.y
    }
}
