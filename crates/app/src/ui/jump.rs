//! Jump anywhere's button at the tab strip's right end, and its card,
//! drawn over the
//! window: the search field on its own dark box, the results under their
//! groups' labels, each with its kind's chip, the letters that matched
//! brightened and each command's key on a keycap, the selected one lime;
//! and a footer that says how to move, or why a pick didn't run.

mod snippet;

pub(super) use snippet::enter_does;

use super::canvas::Canvas;
use super::menu_look;
use super::scene::{Item, Look, Scene, Target, baseline, magnifier, over};
use super::text::{Face, Fonts};
use crate::language::messages::jump as says;
use crate::language::{Message, Shown, Theirs};
use crate::model::jump::{Jump, Listed, Target as JumpTarget};
use crate::model::jump_order::{Group, group};
use crate::model::layout::Rect;
use crate::model::theme::{Rgba, UiColours};

/// Result rows shown at once; the list scrolls to keep the selection in view.
pub const VISIBLE: usize = 9;
/// A result row's height, and a group's label's above its first row.
const ROW: f32 = 44.0;
const LABEL: f32 = 30.0;
/// The search field's height, and the card's padding around it and its rows.
const FIELD: f32 = 48.0;
const INSET: f32 = 8.0;
/// The footer's height.
const FOOTER: f32 = 36.0;
/// The card's corners.
const RADIUS: f32 = 18.0;
/// A result's kind chip.
const CHIP: f32 = 28.0;

/// The first result shown, so that `selected` is in view.
pub fn first_shown(jump: &Jump) -> usize {
    jump.selected.unwrap_or(0).saturating_sub(VISIBLE - 1).min(jump.results.len().saturating_sub(VISIBLE))
}

#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what
fn text(
    s: &mut Scene,
    fonts: &Fonts,
    face: Face,
    size: f32,
    x: f32,
    y: f32,
    h: f32,
    colour: crate::model::theme::Rgba,
    t: impl Into<Shown>,
) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t.into(),
    });
}

/// Draw `jump` over everything (a scrim, then the card), with its hits on
/// top: a click on a result picks it, a click outside closes it. `does` is
/// what Enter does with the one selected.
pub fn draw(s: &mut Scene, jump: &Jump, does: Message, look: &Look, fonts: &mut Fonts) {
    // Enter and a click grant control directly. Keep the action, recipient
    // and keyboard hint together in the person's own type.
    let rows = shown(jump);
    let grant =
        rows.iter().any(|r| jump.result(r.result).is_some_and(|item| matches!(item.target, JumpTarget::HandOver(_))));
    let own = grant.then(|| look.person_look());
    let look = own.as_deref().unwrap_or(look);
    let ui = &look.theme.ui;
    let (w, h) = s.size;
    s.rect(Rect::new(0.0, 0.0, w, h), ui.window.with_alpha(0.55), 0.0);
    s.unnamed_area(Rect::new(0.0, 0.0, w, h), Target::JumpOutside);
    let width = (w - 48.0).clamp(240.0, 640.0);
    let list = if rows.is_empty() { ROW } else { rows.iter().map(|r| r.height()).sum() };
    let preview = snippet::preview_height(jump);
    let height = INSET + FIELD + 6.0 + list + preview + 6.0 + 1.0 + FOOTER;
    let card = Rect::new(((w - width) / 2.0).round(), (h * 0.12).clamp(16.0, 96.0).round(), width, height);
    s.rect(card, if grant { Rgba { a: 255, ..ui.dialog } } else { ui.dialog }, RADIUS);
    s.unnamed_area(card, Target::JumpCard);
    field(s, look, fonts, jump, Rect::new(card.x + INSET, card.y + INSET, card.w - 2.0 * INSET, FIELD));
    let mut y = card.y + INSET + FIELD + 6.0;
    if rows.is_empty() {
        let none = if jump.query.is_empty() { says::nothing() } else { says::nothing_matches() };
        text(s, fonts, Face::Ui, look.ui_size, card.x + 18.0, y, ROW, ui.label, look.show(none));
    }
    for row in rows {
        if let Some(group) = row.label {
            menu_look::label(
                s,
                look,
                fonts,
                Rect::new(card.x + INSET + 10.0, y + 6.0, 0.0, LABEL - 6.0),
                look.show(group.label()),
            );
            y += LABEL;
        }
        let at = ResultAt { i: row.result, row: Rect::new(card.x + INSET, y, card.w - 2.0 * INSET, ROW) };
        result(s, look, fonts, jump, at);
        y += ROW;
    }
    let under = Rect::new(card.x + INSET, card.bottom() - FOOTER - 7.0 - preview, card.w - 2.0 * INSET, preview);
    snippet::preview(&mut Canvas { s, look, fonts }, jump, under);
    let y = card.bottom() - FOOTER - 1.0;
    s.rect(Rect::new(card.x + INSET + 4.0, y, card.w - 2.0 * INSET - 8.0, 1.0), ui.divider, 0.0);
    footer(
        s,
        look,
        fonts,
        Footer { jump, does },
        Rect::new(card.x + INSET + 10.0, y + 1.0, card.w - 2.0 * INSET - 20.0, FOOTER),
    );
}

/// One result shown, with its group's label before it where its group
/// starts.
struct ResultRow {
    result: usize,
    label: Option<Group>,
}

impl ResultRow {
    fn height(&self) -> f32 {
        ROW + if self.label.is_some() { LABEL } else { 0.0 }
    }
}

/// The results in view, each with its group's label where its group starts
/// (the first in view always says its group).
fn shown(jump: &Jump) -> Vec<ResultRow> {
    let first = first_shown(jump);
    let mut last = None;
    let mut rows = Vec::new();
    for i in first..(first + VISIBLE).min(jump.results.len()) {
        let Some(item) = jump.result(i) else { continue };
        let g = group(&item.target);
        rows.push(ResultRow { result: i, label: (last != Some(g)).then_some(g) });
        last = Some(g);
    }
    rows
}

/// The search field in `at`, on its own dark box: a magnifier, then what's
/// typed (or what it searches), and esc's key at its right.
fn field(s: &mut Scene, look: &Look, fonts: &mut Fonts, jump: &Jump, at: Rect) {
    let ui = &look.theme.ui;
    s.boxed(at, ui.field, ui.dialog_border, 1.0, 13.0);
    let size = look.ui_size * 15.0 / 13.0;
    magnifier(s, at.x + 14.0, at.y + (at.h - 15.0) / 2.0, 15.0, ui.label);
    let x = at.x + 14.0 + 15.0 + 12.0;
    let esc = menu_look::keycap(s, look, fonts, Rect::new(at.right() - 12.0, at.y + at.h / 2.0, 0.0, 0.0), "esc");
    let room = esc - 12.0 - x;
    if jump.query.is_empty() && jump.marked.is_none() {
        let hint = fonts.fit_shown(Face::Ui, size, look.show(jump.hint()), room - 4.0);
        text(s, fonts, Face::Ui, size, x + 4.0, at.y, at.h, ui.label, hint);
        caret(s, look, x, at.y, at.h);
        return;
    }
    // The end of the query shows when it's longer than the field.
    let query = tail(fonts, size, &jump.query, room - 40.0);
    let qw = fonts.measure(Face::Ui, size, &query);
    text(s, fonts, Face::Ui, size, x, at.y, at.h, ui.text, look.show(Theirs::typed(query)));
    let mut end = x + qw;
    if let Some(marked) = &jump.marked {
        let marked = fonts.fit(Face::Ui, size, marked, (esc - 12.0 - end).max(0.0));
        let mw = fonts.measure(Face::Ui, size, &marked);
        text(s, fonts, Face::Ui, size, end, at.y, at.h, ui.text, look.show(Theirs::typed(marked)));
        s.rect(Rect::new(end, at.y + at.h / 2.0 + size * 0.6, mw, 1.0), ui.text, 0.0);
        end += mw;
    }
    caret(s, look, end + 1.0, at.y, at.h);
}

/// Result `i` in its row: its kind's chip, its name with the letters that
/// matched brighter, and at its right the key that runs it on a keycap, or
/// what it is. The one selected is lime, as the sidebar's current row.
fn result(s: &mut Scene, look: &Look, fonts: &mut Fonts, jump: &Jump, at: ResultAt) {
    let ResultAt { i, row } = at;
    let Some(item) = jump.result(i) else { return };
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let selected = jump.selected == Some(i);
    let hovered = look.hover == Some(Target::JumpItem(i));
    if selected {
        s.rect(row, ui.accent, 12.0);
    } else if hovered {
        s.rect(row, over(ui.text.with_alpha(0.06), ui.dialog), 12.0);
    }
    let (lit, dim) = if selected { (ui.text_on_accent, ui.text_on_accent) } else { (ui.text, ui.muted) };
    let chip = Rect::new(row.x + 8.0, row.y + (ROW - CHIP) / 2.0, CHIP, CHIP);
    kind_chip(s, ui, &item.target, chip, selected);
    // Right: the key that runs it, or what it is.
    let rx = match &item.key {
        Some(key) => menu_look::keycap(s, look, fonts, Rect::new(row.right() - 10.0, row.y + ROW / 2.0, 0.0, 0.0), key),
        None => detail(&mut Canvas { s, look, fonts }, item, row, selected),
    };
    let x = chip.right() + 12.0;
    let words = fonts.fit_shown(Face::UiMedium, base, item.title.clone(), (rx - 16.0 - x).max(0.0));
    let title = Title { words: &words, matched: &jump.results[i].matched, x, row, size: base, lit, dim };
    lit_title(s, fonts, &title);
    s.hit_area(row, Target::JumpItem(i), item.title.clone());
}

/// More about `item` at the right of its row, a snippet's its command: where
/// it starts.
fn detail(c: &mut Canvas, item: &Listed, row: Rect, selected: bool) -> f32 {
    let right = row.right() - 12.0;
    let Some(detail) = &item.detail else { return right };
    let ui = &c.look.theme.ui;
    let colour = if selected { ui.text_on_accent.with_alpha(0.7) } else { ui.label };
    if matches!(item.target, JumpTarget::Snippet(_) | JumpTarget::QuickAction { snippet: true, .. }) {
        let tag = item.runs.as_ref().map(|(_, tag)| tag);
        return snippet::detail(c, detail.text(), tag, row, colour);
    }
    let small = c.look.ui_size * 12.0 / 13.0;
    let x = right - c.fonts.measure(Face::Ui, small, detail.text());
    text(c.s, c.fonts, Face::Ui, small, x, row.y, ROW, colour, detail.clone());
    x
}

/// Which result goes in which row.
struct ResultAt {
    i: usize,
    row: Rect,
}

/// A result's name as drawn: its words, the characters that matched,
/// where it starts in its row, its size, and its matched and other
/// characters' colours.
struct Title<'a> {
    words: &'a Shown,
    matched: &'a [usize],
    x: f32,
    row: Rect,
    size: f32,
    lit: Rgba,
    dim: Rgba,
}

/// `title`, the characters that matched in its lit colour.
fn lit_title(s: &mut Scene, fonts: &mut Fonts, title: &Title) {
    let (mut x, size, row) = (title.x, title.size, title.row);
    let mut runs: Vec<(bool, String)> = Vec::new();
    for (i, c) in title.words.text().chars().enumerate() {
        let lit = title.matched.contains(&i);
        match runs.last_mut() {
            Some((run_lit, run)) if *run_lit == lit => run.push(c),
            _ => runs.push((lit, c.to_string())),
        }
    }
    let (lit, words): (Vec<bool>, Vec<String>) = runs.into_iter().unzip();
    for (lit, run) in lit.into_iter().zip(title.words.split(words)) {
        let rw = fonts.measure(Face::UiMedium, size, run.text());
        let colour = if lit { title.lit } else { title.dim };
        text(s, fonts, Face::UiMedium, size, x, row.y, row.h, colour, run);
        x += rw;
    }
}

/// The chip before a result: a terminal for a tab, session or terminal, a
/// server for a machine, a pushpin for a pin, lines of text for a snippet, a
/// chevron for anything else run.
fn kind_chip(s: &mut Scene, ui: &UiColours, target: &JumpTarget, chip: Rect, selected: bool) {
    let (fill, colour) = if selected {
        (ui.text_on_accent.with_alpha(0.12), ui.text_on_accent)
    } else {
        (over(ui.text.with_alpha(0.07), ui.dialog), ui.secondary)
    };
    s.rect(chip, fill, 9.0);
    let (cx, cy) = (chip.x + chip.w / 2.0, chip.y + chip.h / 2.0);
    match target {
        JumpTarget::Machine(_) => super::sidebar::server_icon(s, cx - 6.0, cy - 6.0, 12.0, colour),
        JumpTarget::Pin { .. } => super::files::pin_icon(s, cx - 6.0, cy - 6.0, 12.0, true, colour),
        JumpTarget::Tab(_) | JumpTarget::Session { .. } | JumpTarget::Terminal { .. } => {
            super::panebar::icons::terminal_icon(s, cx, cy, 12.0, colour);
        }
        JumpTarget::Snippet(_) => {
            for (y, length) in [(-4.0, 11.0), (0.0, 11.0), (4.0, 6.0)] {
                s.line((cx - 5.5, cy + y), (cx - 5.5 + length, cy + y), 1.5, colour);
            }
        }
        JumpTarget::QuickAction { .. } => {
            let icon = Rect::new(cx - 6.0, cy - 6.0, 12.0, 12.0);
            super::quick_actions::draw_glyph(s, crate::model::quick_actions::Glyph::Bolt, icon, colour);
        }
        _ => {
            s.line((cx - 2.0, cy - 4.0), (cx + 2.0, cy), 1.5, colour);
            s.line((cx + 2.0, cy), (cx - 2.0, cy + 4.0), 1.5, colour);
        }
    }
}

/// What the footer says: of `jump`, and what Enter does.
struct Footer<'a> {
    jump: &'a Jump,
    does: Message,
}

/// The footer in `at`: why the last pick didn't run, or how to move (each
/// key on a keycap); how many results at its right.
fn footer(s: &mut Scene, look: &Look, fonts: &mut Fonts, of: Footer, at: Rect) {
    let Footer { jump, does } = of;
    let ui = &look.theme.ui;
    let small = look.ui_size * 11.5 / 13.0;
    let count = look.show(says::count(jump.count as u64));
    let cw = fonts.measure(Face::Ui, small, count.text());
    text(s, fonts, Face::Ui, small, at.right() - cw, at.y, at.h, ui.label, count);
    if let Some(why) = &jump.message {
        let note = fonts.fit_shown(Face::Ui, small, look.languages.show(why), at.w - cw - 12.0);
        text(s, fonts, Face::Ui, small, at.x, at.y, at.h, ui.needs_you_text, note);
        return;
    }
    let mut x = at.x;
    for (key, what) in [("↑↓", says::move_key()), ("↵", does)] {
        let kw = fonts.measure(Face::Mono, look.ui_size * 11.0 / 13.0, key) + 12.0;
        x = menu_look::keycap(s, look, fonts, Rect::new(x + kw, at.y + at.h / 2.0, 0.0, 0.0), key) + kw + 6.0;
        let what = look.show(what);
        let ww = fonts.measure(Face::Ui, small, what.text());
        text(s, fonts, Face::Ui, small, x, at.y, at.h, ui.label, what);
        x += ww + 14.0;
    }
}

/// The text field's caret, while the window has the keyboard.
fn caret(s: &mut Scene, look: &Look, x: f32, y: f32, h: f32) {
    if look.focused {
        s.rect(Rect::new(x.round(), y + (h - 20.0) / 2.0, 1.5, 20.0), look.theme.ui.accent, 0.0);
    }
}

/// The end of `text` that fits in `max`, with an ellipsis before it.
fn tail(fonts: &mut Fonts, size: f32, text: &str, max: f32) -> String {
    if fonts.measure(Face::Ui, size, text) <= max {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        let candidate: String = std::iter::once('…').chain(chars[mid..].iter().copied()).collect();
        if fonts.measure(Face::Ui, size, &candidate) <= max { hi = mid } else { lo = mid + 1 }
    }
    std::iter::once('…').chain(chars[lo..].iter().copied()).collect()
}

/// Jump anywhere's button, with the optional mic segment inside its right end.
pub(super) struct Button<'a> {
    pub at: Rect,
    pub search_w: f32,
    pub key: &'a str,
    pub compact: bool,
    pub mic: &'a super::mic_pill::MicPillPlan,
}

/// Draw Jump anywhere's pill at the strip's right end, with the optional mic
/// control integrated inside its right segment.
pub(super) fn button(s: &mut Scene, look: &Look, fonts: &mut Fonts, b: Button) {
    let Button { at: pill, search_w, key: label, compact, mic } = b;
    let ui = &look.theme.ui;
    let hovered = look.hover == Some(Target::Jump);
    let (rest, border, radius) = super::chrome::jump_style(look, pill);
    s.boxed(pill, if hovered && !mic.visible { ui.selected } else { rest }, border, 1.0, radius);

    let search = Rect::new(pill.x, pill.y, search_w.min(pill.w), pill.h);
    if hovered && mic.visible {
        let inset = Rect::new(search.x + 2.0, search.y + 2.0, (search.w - 4.0).max(0.0), (search.h - 4.0).max(0.0));
        s.rect(inset, ui.selected, (radius - 2.0).max(2.0));
    }
    let glass = if compact { (search.w - 12.0) / 2.0 } else { 8.5 };
    magnifier(s, search.x + glass, search.y + (search.h - 12.0) / 2.0, 12.0, ui.muted);
    if !compact {
        let size = look.ui_size * 12.0 / 13.0;
        s.items.push(Item::Text {
            x: search.x + 8.0 + 13.0 + 6.0,
            baseline: baseline(fonts, Face::Ui, size, search.y, search.h),
            face: Face::Ui,
            size,
            spacing: 0.0,
            colour: ui.muted,
            text: look.show(Theirs::keys(label)),
        });
    }
    s.jump = Some((search, compact));
    s.hit_area(search, Target::Jump, look.show(says::open(Theirs::keys(label))));

    if mic.visible {
        let rect = Rect::new(search.right() + 1.0, pill.y, (pill.right() - search.right() - 1.0).max(0.0), pill.h);
        super::mic_pill::draw_inline(s, look, fonts, mic, super::mic_pill::InlineMicSlot { rect, radius });
    }
}
