//! The controls Settings → Quick actions is made of: its shades, buttons,
//! choices on a track, chips, and small marks.

use super::Hit;
use crate::language::{Said, Shown};
use crate::model::layout::Rect;
use crate::model::theme::{Rgba, UiColours};
use crate::ui::canvas::{Canvas, Type};
use crate::ui::files::STROKE;
use crate::ui::scene::{Item, Target, over};
use crate::ui::text::Face;

/// A button's height.
pub(super) const BUTTON: f32 = 30.0;
/// The side of a square icon button.
pub(super) const SQUARE: f32 = 28.0;

/// The colours between the theme's own that the section's surfaces use.
#[derive(Clone, Copy)]
pub(super) struct Shades {
    /// A row's or a button's tile.
    pub tile: Rgba,
    /// That, under the pointer.
    pub hover: Rgba,
    /// A button on a tile, under the pointer; a choice made.
    pub lift: Rgba,
    /// A dashed edge, or one over the page.
    pub edge: Rgba,
    /// What is cut into a tile, and the panel.
    pub well: Rgba,
}

impl Shades {
    pub(super) fn of(ui: &UiColours) -> Shades {
        let raised = |by: f32| over(ui.text.with_alpha(by), ui.pane);
        Shades {
            tile: raised(0.04),
            hover: raised(0.075),
            lift: raised(0.145),
            edge: raised(0.12),
            well: over(ui.field.with_alpha(0.7), ui.pane),
        }
    }
}

/// `text` as the app shows it.
pub(super) fn words(c: &Canvas, text: impl Into<String>) -> Shown {
    c.look.show(Said::AsSent(text.into()))
}

/// How words of `size`, where the look's base is 13, are set.
pub(super) fn set(c: &Canvas, face: Face, size: f32, colour: Rgba) -> Type {
    Type { face, size: c.look.ui_size * size / 13.0, colour }
}

/// `text` in `row` from its left, cut to fit: where it ends.
pub(super) fn text(c: &mut Canvas, row: Rect, set: Type, text: &str) -> f32 {
    let shown = words(c, text);
    c.fitted_shown(row, set, shown)
}

/// `text` in the middle of `row`, cut to fit.
pub(super) fn centred(c: &mut Canvas, row: Rect, set: Type, words: &str) {
    let width = c.measure(set, words).min(row.w);
    text(c, Rect::new(row.x + (row.w - width) / 2.0, row.y, width + 0.5, row.h), set, words);
}

/// `text` ending at `row`'s right: where it starts.
pub(super) fn right_text(c: &mut Canvas, row: Rect, set: Type, words: &str) -> f32 {
    let width = c.measure(set, words).min(row.w);
    text(c, Rect::new(row.right() - width, row.y, width + 0.5, row.h), set, words);
    row.right() - width
}

/// A small heading in capitals.
pub(super) fn caps(c: &mut Canvas, at: Rect, words: &str) {
    let shown = self::words(c, words);
    crate::ui::menu_look::label(c.s, c.look, c.fonts, at, shown);
}

/// Whether the pointer is over `hit`.
pub(super) fn is_over(c: &Canvas, hit: &Hit) -> bool {
    matches!(&c.look.hover, Some(Target::QuickActionsSettings(over)) if over == hit)
}

/// Make `at` clickable, called `label`.
pub(super) fn hit(c: &mut Canvas, at: Rect, hit: Hit, label: impl Into<String>) {
    let label = words(c, label);
    c.s.hit_area(at, Target::QuickActionsSettings(hit), label);
}

/// How a button stands out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// What the form is for.
    Primary,
    Plain,
    /// Plain until the pointer is over it.
    Danger,
    /// Words alone.
    Link,
}

/// A button: what it says, what it is called, and what it does.
pub(super) struct Button<'a> {
    pub words: &'a str,
    pub label: &'a str,
    pub hit: Hit,
    pub kind: Kind,
    /// Whether a `+` goes before its words.
    pub adds: bool,
}

impl Button<'_> {
    /// How wide it is.
    pub(super) fn width(&self, c: &mut Canvas) -> f32 {
        let set = self.set(c, c.ui().text);
        let words = c.measure(set, self.words);
        match self.kind {
            Kind::Link => words,
            _ => words + 26.0 + if self.adds { 19.0 } else { 0.0 },
        }
    }

    fn set(&self, c: &Canvas, colour: Rgba) -> Type {
        match self.kind {
            Kind::Primary => set(c, Face::UiSemibold, 13.0, colour),
            Kind::Plain | Kind::Danger => set(c, Face::UiMedium, 13.0, colour),
            Kind::Link => set(c, Face::Ui, 12.0, colour),
        }
    }

    /// Draw it in `at`.
    pub(super) fn draw(self, c: &mut Canvas, at: Rect) {
        let (ui, shades) = (c.ui(), Shades::of(c.ui()));
        let lit = is_over(c, &self.hit);
        let plain = if lit { shades.lift } else { shades.tile };
        let (fill, colour) = match self.kind {
            Kind::Primary => (ui.accent, ui.text_on_accent),
            Kind::Plain => (plain, ui.text),
            Kind::Danger => (plain, if lit { ui.needs_you_text } else { ui.text }),
            Kind::Link => (Rgba::default(), if lit { ui.text } else { ui.label }),
        };
        if fill.a > 0 {
            c.s.rect(at, fill, at.h / 2.0);
        }
        let set = self.set(c, colour);
        if self.adds {
            let x = at.x + 19.0;
            plus(c, x, at.y + at.h / 2.0, 11.0, colour);
            text(c, Rect::new(x + 12.0, at.y, at.right() - x - 14.0, at.h), set, self.words);
        } else {
            centred(c, at, set, self.words);
        }
        hit(c, at, self.hit, self.label);
    }
}

/// Buttons side by side from `at`'s left, going on to another line where
/// there is no more room: where they end.
pub(super) fn buttons(c: &mut Canvas, at: Rect, all: Vec<Button>) -> f32 {
    let (mut x, mut y) = (at.x, at.y);
    for button in all {
        let width = button.width(c).min(at.w);
        if x > at.x && x + width > at.right() {
            (x, y) = (at.x, y + BUTTON + 6.0);
        }
        button.draw(c, Rect::new(x, y, width, BUTTON));
        x += width + 6.0;
    }
    y + BUTTON
}

/// One of several choices.
pub(super) struct Choice {
    pub words: String,
    pub label: String,
    /// What picking it does; none where it can't be.
    pub hit: Option<Hit>,
    pub on: bool,
}

/// The track choices lie on: its height, its corners, and its colour.
pub(super) struct Track {
    pub height: f32,
    pub radius: f32,
    pub fill: Rgba,
}

/// `choices` side by side on one track over `at`'s width, each as wide as it
/// needs and an equal part of what is left: where it ends.
pub(super) fn segments(c: &mut Canvas, at: Rect, track: Track, choices: Vec<Choice>) -> f32 {
    const PAD: f32 = 3.0;
    let ui = c.ui();
    let shades = Shades::of(ui);
    c.s.rect(Rect::new(at.x, at.y, at.w, track.height), track.fill, track.radius);
    let size = if track.height > 36.0 { 13.0 } else { 12.0 };
    let semibold = set(c, Face::UiSemibold, size, ui.text);
    let needs: Vec<f32> = choices.iter().map(|choice| c.measure(semibold, &choice.words) + 16.0).collect();
    let share = (at.w - 2.0 * PAD - needs.iter().sum::<f32>()) / needs.len().max(1) as f32;
    let mut x = at.x + PAD;
    for (choice, need) in choices.into_iter().zip(needs) {
        let seg = Rect::new(x, at.y + PAD, (need + share).max(10.0), track.height - 2.0 * PAD);
        x = seg.right();
        let lit = choice.hit.as_ref().is_some_and(|h| is_over(c, h));
        if choice.on {
            c.s.rect(seg, shades.lift, track.radius - PAD);
        }
        let colour = if choice.on || lit { ui.text } else { ui.label };
        let face = if choice.on { Face::UiSemibold } else { Face::UiMedium };
        let set = set(c, face, size, colour);
        centred(c, seg.inset(0.0, 3.0, 0.0, 3.0), set, &choice.words);
        if let Some(does) = choice.hit {
            hit(c, seg, does, choice.label);
        }
    }
    at.y + track.height
}

/// `choices` as chips, any of which may be on: where they end.
pub(super) fn chips(c: &mut Canvas, at: Rect, choices: Vec<Choice>) -> f32 {
    let (mut x, mut y) = (at.x, at.y);
    for choice in choices {
        // As wide off as on, so picking one moves none of the others.
        let width = (c.measure(chip_words(c, &choice), &choice.words) + 23.0 + TICKED).min(at.w);
        if x > at.x && x + width > at.right() {
            (x, y) = (at.x, y + CHIP + 5.0);
        }
        chip(c, Rect::new(x, y, width, CHIP), choice);
        x += width + 5.0;
    }
    y + CHIP
}

/// A chip's height, and what its tick takes before its words.
const CHIP: f32 = 28.0;
const TICKED: f32 = 18.0;

fn chip_words(c: &Canvas, choice: &Choice) -> Type {
    let ui = c.ui();
    let lit = choice.hit.as_ref().is_some_and(|h| is_over(c, h));
    let colour = if choice.on || lit { ui.text } else { ui.label };
    set(c, Face::UiMedium, 12.0, colour.with_alpha(if choice.hit.is_some() { 1.0 } else { 0.4 }))
}

fn chip(c: &mut Canvas, at: Rect, choice: Choice) {
    let (ui, words) = (c.ui(), chip_words(c, &choice));
    let shades = Shades::of(ui);
    let fill = if choice.on { over(ui.focus.with_alpha(0.16), shades.well) } else { shades.tile };
    c.s.rect(at, fill, at.h / 2.0);
    if choice.on {
        tick(c, at.x + 17.0, at.y + at.h / 2.0, ui.focus);
    }
    let from = at.x + 11.0 + if choice.on { TICKED } else { TICKED / 2.0 };
    text(c, Rect::new(from, at.y, at.right() - 9.0 - from, at.h), words, &choice.words);
    hit(c, at, choice.hit.unwrap_or(Hit::Nothing), choice.label);
}

/// A square button with a mark that `mark` draws in its middle.
pub(super) fn square(c: &mut Canvas, at: Rect, does: Hit, label: &str, mark: fn(&mut Canvas, f32, f32, Rgba)) {
    let (ui, lit) = (c.ui(), is_over(c, &does));
    if lit {
        c.s.rect(at, Shades::of(ui).lift, 9.0);
    }
    mark(c, at.x + at.w / 2.0, at.y + at.h / 2.0, if lit { ui.text } else { ui.muted });
    hit(c, at, does, label);
}

/// A cross centred at `(x, y)`.
pub(super) fn cross(c: &mut Canvas, x: f32, y: f32, colour: Rgba) {
    crate::ui::panebar::icons::cross(c.s, x, y, 9.0, colour);
}

/// Three dots centred at `(x, y)`.
pub(super) fn dots(c: &mut Canvas, x: f32, y: f32, colour: Rgba) {
    crate::ui::quick_actions::draw_dots(c.s, Rect::new(x - 8.0, y - 8.0, 16.0, 16.0), colour);
}

/// A plus `size` wide centred at `(x, y)`.
pub(super) fn plus(c: &mut Canvas, x: f32, y: f32, size: f32, colour: Rgba) {
    let half = size / 2.0;
    c.s.line((x - half, y), (x + half, y), STROKE, colour);
    c.s.line((x, y - half), (x, y + half), STROKE, colour);
}

/// A tick centred at `(x, y)`.
pub(super) fn tick(c: &mut Canvas, x: f32, y: f32, colour: Rgba) {
    c.s.line((x - 4.0, y), (x - 1.2, y + 3.0), STROKE, colour);
    c.s.line((x - 1.2, y + 3.0), (x + 4.2, y - 3.2), STROKE, colour);
}

/// The dots a row is dragged by, centred at `(x, y)`.
pub(super) fn grip(c: &mut Canvas, x: f32, y: f32, colour: Rgba) {
    for dx in [-2.0, 2.0] {
        for dy in [-5.0, 0.0, 5.0] {
            c.s.dot(x + dx, y + dy, 2.3, colour);
        }
    }
}

/// The edge of `at` in dashes of `colour`.
pub(super) fn dashed(c: &mut Canvas, at: Rect, colour: Rgba) {
    const DASH: f32 = 5.0;
    const CORNER: f32 = 12.0;
    let along = |from: f32, to: f32| {
        let n = ((to - from) / (2.0 * DASH)).floor().max(1.0);
        let step = (to - from) / n;
        (0..n as usize).map(move |i| from + step * i as f32 + DASH / 2.0)
    };
    for x in along(at.x + CORNER, at.right() - CORNER) {
        for y in [at.y, at.bottom()] {
            c.s.line((x, y), (x + DASH, y), 1.5, colour);
        }
    }
    for y in along(at.y + CORNER, at.bottom() - CORNER) {
        for x in [at.x, at.right()] {
            c.s.line((x, y), (x, y + DASH), 1.5, colour);
        }
    }
}

/// Whatever `draw` draws, at `alpha` of its opacity.
pub(super) fn faded<T>(c: &mut Canvas, alpha: f32, draw: impl FnOnce(&mut Canvas) -> T) -> T {
    let from = c.s.items.len();
    let done = draw(c);
    for item in &mut c.s.items[from..] {
        match item {
            Item::Rect { fill, border, .. } => {
                (*fill, *border) = (fill.with_alpha(alpha), border.with_alpha(alpha));
            }
            Item::Text { colour, .. }
            | Item::Glyph { colour, .. }
            | Item::Triangle { colour, .. }
            | Item::Line { colour, .. } => *colour = colour.with_alpha(alpha),
            Item::Svg { alpha: own, .. } => *own *= alpha,
            Item::Snapshot(_) | Item::Paint(_) | Item::Clip(_) | Item::Surface { .. } => {}
        }
    }
    done
}

/// Where in `area` is nearest to `rect`, which is out of it: nothing to
/// click, on the side it went out at.
fn edge_nearest(rect: Rect, area: Rect) -> Rect {
    let (x, y) = (rect.x.clamp(area.x, area.right()), rect.y.clamp(area.y, area.bottom()));
    Rect::new(x, y, 0.0, 0.0)
}

/// Whatever `draw` draws, only inside `at`; what it makes clickable too.
pub(super) fn clipped<T>(c: &mut Canvas, at: Rect, draw: impl FnOnce(&mut Canvas) -> T) -> T {
    let outer = c.s.clip_now();
    let nothing = Rect::new(at.x, at.y, 0.0, 0.0);
    let inner = outer.map_or(at, |o| crate::ui::scene::clip(at, o).unwrap_or(nothing));
    c.s.items.push(Item::Clip(Some(inner)));
    let from = c.s.hits.len();
    let done = draw(c);
    c.s.items.push(Item::Clip(outer));
    for hit in &mut c.s.hits[from..] {
        hit.rect = crate::ui::scene::clip(hit.rect, inner).unwrap_or_else(|| edge_nearest(hit.rect, inner));
    }
    done
}
