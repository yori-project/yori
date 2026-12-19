//! A scrollable review with a fixed confirmation area. Only the explicit
//! removal button confirms, and only after the machine has answered.

use super::super::canvas::Type;
use super::super::changes::{checkbox, sizes::Sizes};
use super::super::machines::{BUTTON, button};
use super::super::scene::over;
use super::super::text::Face;
use super::Tab;
use crate::model::layout::Rect;
use crate::model::worktrees::Hit;
use crate::model::worktrees::batch::{Action, Individual, Item, Phase, Review};
use crate::model::worktrees::rows::folder_name;

const WIDTH: f32 = 580.0;
const LINE: f32 = 22.0;

pub(super) fn draw(tab: &mut Tab, review: &Review, area: Rect, machine: &str, next: Option<Individual>) {
    let ui = tab.c.ui();
    let width = WIDTH.min(area.w - 2.0 * Review::MARGIN).max(0.0);
    let shown = review.visible(area.h);
    let height = Review::FIXED + shown as f32 * Review::ROW;
    let card = Rect::new(area.x + (area.w - width) / 2.0, area.y + ((area.h - height) / 2.0).max(0.0), width, height);
    tab.c.s.rect(area, ui.window.with_alpha(0.58), tab.c.look.theme.pane.radius);
    let outside = tab.target(Hit::Batch(Action::Close));
    tab.c.s.hit_area(area, outside, "");
    tab.c.s.rect(card, ui.dialog, 18.0);
    let inside = tab.target(Hit::Batch(Action::Scroll));
    tab.c.s.hit_area(card, inside, "");
    let inner =
        Rect::new(card.x + Review::PAD, card.y + Review::PAD, width - 2.0 * Review::PAD, height - 2.0 * Review::PAD);
    heading(tab, review, inner, machine);
    let first = review.scroll.min(review.items.len() - shown);
    let mut y = inner.y + Review::HEAD;
    for item in review.items.iter().skip(first).take(shown) {
        item_row(tab, item, Rect::new(inner.x, y, inner.w, Review::ROW));
        y += Review::ROW;
    }
    if shown < review.items.len() {
        let step = shown as f32 * Review::ROW / review.items.len() as f32;
        let thumb =
            Rect::new(inner.right() + 6.0, inner.y + Review::HEAD + first as f32 * step, 4.0, shown as f32 * step);
        tab.c.s.rect(thumb, ui.muted, 2.0);
    }
    footer(tab, review, Rect::new(inner.x, y, inner.w, Review::FOOT), next);
}

fn heading(tab: &mut Tab, review: &Review, inner: Rect, machine: &str) {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let n = review.items.len();
    let (title, detail) = match review.phase {
        Phase::Checking(_) => ("Checking worktrees…".into(), format!("{n} selected")),
        Phase::Review => (format!("{}?", remove_words(review)), review.summary()),
        Phase::Removing(i) => ("Cleaning up…".into(), format!("Worktree {} of {n}", i + 1)),
        Phase::Verifying(_) => ("Verifying removals…".into(), "Refreshing the list".into()),
        Phase::Done => ("Cleanup results".into(), review.result()),
    };
    let detail =
        if review.phase == Phase::Done { format!("{detail} · {machine}") } else { format!("{machine} · {detail}") };
    tab.c.fitted(
        Rect::new(inner.x, inner.y, inner.w, 28.0),
        Type { face: Face::UiSemibold, size: (z.base * 1.4).round(), colour: ui.text },
        &title,
    );
    tab.c.fitted(
        Rect::new(inner.x, inner.y + 28.0, inner.w, LINE),
        Type { face: Face::Ui, size: z.small, colour: ui.secondary },
        &detail,
    );
}

fn remove_words(review: &Review) -> String {
    match review.pending() {
        1 => "Remove 1 worktree".into(),
        n => format!("Remove {n} worktrees"),
    }
}

fn item_row(tab: &mut Tab, item: &Item, row: Rect) {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let fill = over(ui.text.with_alpha(0.05), ui.dialog);
    tab.c.s.rect(Rect::new(row.x, row.y, row.w, row.h - 2.0), fill, 10.0);
    let x = row.x + 12.0;
    let right = row.right() - 12.0;
    let status = item.status();
    let colour = if item.problem() { ui.needs_you_text } else { ui.secondary };
    let set = Type { face: Face::UiMedium, size: z.small, colour };
    let width = tab.c.measure(set, &status).min(row.w * 0.55);
    tab.c.fitted(Rect::new(right - width, row.y + 5.0, width, LINE), set, &status);
    let name = format!("{}  ·  {}", folder_name(&item.path), item.head());
    tab.c.fitted(
        Rect::new(x, row.y + 5.0, right - width - x - 10.0, LINE),
        Type { face: Face::UiSemibold, size: z.base, colour: ui.text },
        &name,
    );
    let path = item.path.display().to_string();
    let shown = tab.c.fonts.fit_tail(Face::Mono, z.mono_small, &path, right - x);
    tab.c.text(
        Rect::new(x, row.y + 26.0, 0.0, LINE),
        Type { face: Face::Mono, size: z.mono_small, colour: ui.label },
        shown,
    );
    let target = tab.target(Hit::Batch(Action::Scroll));
    tab.c.s.hit_area(row, target, format!("{name} · {path} · {status}"));
}

fn footer(tab: &mut Tab, review: &Review, area: Rect, next: Option<Individual>) {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let y = area.bottom() - BUTTON;
    if review.busy() {
        let progress = match review.phase {
            Phase::Removing(index) => index as f32 / review.items.len() as f32,
            _ => 1.0,
        };
        tab.c.s.rect(Rect::new(area.x, area.y + 20.0, area.w, 4.0), ui.border, 2.0);
        tab.c.s.rect(Rect::new(area.x, area.y + 20.0, area.w * progress, 4.0), ui.accent, 2.0);
        return;
    }
    let mut right = area.right();
    if review.phase == Phase::Review {
        if review.has_branches() {
            let hit = Hit::Batch(Action::Branches);
            let label = "Also delete merged branches";
            let line = Rect::new(area.x, area.y + 12.0, area.w, LINE);
            checkbox(tab.c.s, tab.c.look, line.x, line.y + LINE / 2.0, review.delete_branches, tab.hovered(&hit));
            tab.c.fitted(
                Rect::new(line.x + 22.0, line.y, line.w - 22.0, LINE),
                Type { face: Face::Ui, size: z.base, colour: ui.secondary },
                label,
            );
            let target = tab.target(hit);
            tab.c.s.hit_area(line, target, label);
        }
        let words = remove_words(review);
        let target = tab.target(Hit::Batch(Action::Confirm));
        right = button(tab.c.s, tab.c.look, tab.c.fonts, right, y, &words, target, words.clone(), true).x - 10.0;
    }
    if let Some(item) = next {
        let bar = Rect::new(area.x, y, area.w, BUTTON);
        right = super::toolbar::review_button(tab, bar, Some(item)) - 10.0;
    }
    let label = if review.phase == Phase::Done { "Done" } else { "Cancel" };
    let target = tab.target(Hit::Batch(Action::Close));
    button(tab.c.s, tab.c.look, tab.c.fonts, right, y, label, target, label.into(), false);
}
