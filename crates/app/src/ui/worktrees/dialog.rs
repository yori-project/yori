//! Clean up's dialog: the
//! question, the worktree's path, what would go on a soft box, "Also
//! delete branch … if merged", what git said when it refused on a red one,
//! and Cancel beside Remove, which is the lime, default button only for a
//! worktree with nothing to lose, and "Remove anyway" only after a
//! refusal.

use super::super::canvas::Type;
use super::super::changes::checkbox;
use super::super::changes::sizes::Sizes;
use super::super::machines::{BUTTON, button, wrap_shown};
use super::super::scene::over;
use super::super::text::Face;
use super::Tab;
use crate::language::messages::{words, worktrees};
use crate::language::{Said, Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::worktrees::Hit;
use crate::model::worktrees::clean_up::{Button, CleanUp};

/// The card's width, its padding and its corners.
const WIDTH: f32 = 520.0;
const PAD: f32 = 24.0;
const RADIUS: f32 = 18.0;
/// The question's line, and one line of its words.
const QUESTION: f32 = 28.0;
const LINE: f32 = 20.0;
/// The padding inside the boxes for what would go and what git said.
const BOX_PAD: f32 = 12.0;
/// Between the dialog's parts.
const GAP: f32 = 14.0;

/// What would go, and what git said when it refused, each wrapped to
/// `width`.
fn body(tab: &mut Tab, dialog: &CleanUp, width: f32) -> (Vec<Shown>, Vec<Shown>) {
    let z = Sizes::of(tab.c.look);
    let mut wrapped = |said: &Said| {
        let shown = tab.c.look.show(said.clone());
        wrap_shown(tab.c.fonts, Face::Ui, z.small, &shown, width)
    };
    let lose = dialog.lose.lines.iter().flat_map(&mut wrapped).collect();
    let said = dialog.said().map(&mut wrapped).unwrap_or_default();
    (lose, said)
}

/// The dialog over the tab's `area`: a click outside it cancels.
pub(super) fn draw(tab: &mut Tab, dialog: &CleanUp, area: Rect) {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let outside = tab.target(Hit::Cancel);
    tab.c.s.rect(area, ui.window.with_alpha(0.55), tab.c.look.theme.pane.radius);
    tab.c.s.hit_area(area, outside, "");
    let width = WIDTH.min(area.w - 16.0).max(0.0);
    let inner = width - 2.0 * PAD;
    let (lose, said) = body(tab, dialog, inner - 2.0 * BOX_PAD);
    let boxed = |n: usize| if n == 0 { 0.0 } else { n as f32 * LINE + 2.0 * BOX_PAD + GAP };
    let branch = if dialog.lose.branch.is_some() { LINE + GAP } else { 0.0 };
    let height = PAD + QUESTION + LINE + GAP + boxed(lose.len()) + branch + boxed(said.len()) + BUTTON + PAD;
    let card = Rect::new(
        (area.x + (area.w - width) / 2.0).round(),
        (area.y + ((area.h - height) / 3.0).max(8.0)).round(),
        width,
        height,
    );
    tab.c.s.rect(card, ui.dialog, RADIUS);
    let inside = tab.target(Hit::Dialog);
    tab.c.s.hit_area(card, inside, "");
    let x = card.x + PAD;
    let mut y = card.y + PAD;
    let question = (tab.c.look.ui_size * 18.0 / 13.0).round();
    let asked = tab.c.look.show(dialog.question());
    tab.c.fitted_shown(
        Rect::new(x, y, inner, QUESTION),
        Type { face: Face::UiSemibold, size: question, colour: ui.text },
        asked,
    );
    y += QUESTION;
    let path = tab.c.fonts.fit_tail(Face::Mono, z.mono_small, &dialog.lose.path.display().to_string(), inner);
    let path = tab.c.look.show(Theirs::path(path));
    tab.c.text(Rect::new(x, y, 0.0, LINE), Type { face: Face::Mono, size: z.mono_small, colour: ui.label }, path);
    y += LINE + GAP;
    y = words_box(tab, Rect::new(x, y, inner, 0.0), &lose, (over(ui.text.with_alpha(0.06), ui.dialog), ui.secondary));
    if let Some(branch) = &dialog.lose.branch {
        delete_branch(tab, dialog, branch, Rect::new(x, y, inner, LINE));
        y += LINE + GAP;
    }
    words_box(
        tab,
        Rect::new(x, y, inner, 0.0),
        &said,
        (over(ui.needs_you.with_alpha(0.1), ui.dialog), ui.needs_you_text),
    );
    buttons(tab, dialog, Rect::new(x, card.bottom() - PAD - BUTTON, inner, BUTTON));
}

/// `lines` on a box `(fill, words' colour)` at the top of `at`: where the
/// next part starts (`at.y` itself for no lines).
fn words_box(tab: &mut Tab, at: Rect, lines: &[Shown], colours: (Rgba, Rgba)) -> f32 {
    if lines.is_empty() {
        return at.y;
    }
    let z = Sizes::of(tab.c.look);
    let r = Rect::new(at.x, at.y, at.w, lines.len() as f32 * LINE + 2.0 * BOX_PAD);
    tab.c.s.rect(r, colours.0, 12.0);
    let set = Type { face: Face::Ui, size: z.small, colour: colours.1 };
    for (i, line) in lines.iter().enumerate() {
        tab.c.text(Rect::new(r.x + BOX_PAD, r.y + BOX_PAD + i as f32 * LINE, 0.0, LINE), set, line.clone());
    }
    r.bottom() + GAP
}

/// "Also delete branch … if merged", with its checkbox, in `row`.
fn delete_branch(tab: &mut Tab, dialog: &CleanUp, branch: &str, row: Rect) {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let hit = Hit::DeleteBranch;
    let label = tab.c.look.show(worktrees::delete_branch(Theirs::name(branch)));
    checkbox(tab.c.s, tab.c.look, row.x, row.y + row.h / 2.0, dialog.delete_branch(), tab.hovered(&hit));
    tab.c.fitted_shown(
        Rect::new(row.x + 21.0, row.y, row.w - 21.0, row.h),
        Type { face: Face::Ui, size: z.small, colour: ui.secondary },
        label.clone(),
    );
    let target = tab.target(hit);
    tab.c.s.hit_area(row, target, label);
}

/// Remove (or Remove anyway; or, in plain words with nothing to click,
/// Checking… and Removing…) at the right of `row`, Cancel to its left.
/// Remove is filled only while it is the default.
fn buttons(tab: &mut Tab, dialog: &CleanUp, row: Rect) {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let first = dialog.button();
    let label = tab.c.look.show(first.label());
    let mut left = row.right();
    if dialog.remove_is_default() {
        let width = tab.c.fonts.measure(Face::UiSemibold, z.small, label.text()) + 32.0;
        let r = Rect::new(row.right() - width, row.y, width, row.h);
        let hit = Hit::Remove;
        let fill = if tab.hovered(&hit) { over(ui.text.with_alpha(0.12), ui.accent) } else { ui.accent };
        tab.c.s.rect(r, fill, r.h / 2.0);
        tab.c.text(
            Rect::new(r.x + 16.0, r.y, 0.0, r.h),
            Type { face: Face::UiSemibold, size: z.small, colour: ui.text_on_accent },
            label.clone(),
        );
        let target = tab.target(hit);
        tab.c.s.hit_area(r, target, label);
        left = r.x;
    } else if matches!(first, Button::Removing | Button::Checking) {
        let width = tab.c.fonts.measure(Face::UiMedium, z.small, label.text()) + 20.0;
        left = row.right() - width;
        tab.c.text(
            Rect::new(left + 10.0, row.y, 0.0, row.h),
            Type { face: Face::UiMedium, size: z.small, colour: ui.label },
            label,
        );
    } else {
        let target = tab.target(Hit::Remove);
        left = button(tab.c.s, tab.c.look, tab.c.fonts, left, row.y, label.clone(), target, label, true).x;
    }
    if !dialog.is_removing() {
        let target = tab.target(Hit::Cancel);
        let cancel = tab.c.look.show(words::cancel());
        button(tab.c.s, tab.c.look, tab.c.fonts, left - 8.0, row.y, cancel.clone(), target, cancel, false);
    }
}
