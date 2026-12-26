//! Filter and selection controls stay above the list and file preview.

use super::super::canvas::Type;
use super::super::changes::sizes::Sizes;
use super::super::machines::BUTTON;
use super::super::scene::over;
use super::super::text::Face;
use super::Tab;
use crate::language::messages::{words, worktrees};
use crate::language::{Message, Theirs};
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use crate::model::worktrees::Hit;
use crate::model::worktrees::batch::{Action, Individual};
use crate::model::worktrees::view::View;

const TOP: f32 = 76.0;
const GAP: f32 = 10.0;
const PAD: f32 = 12.0;

pub(super) fn draw(tab: &mut Tab, w: &Workspace, view: &View, area: Rect) {
    let Some(listing) = w.worktrees.listings.get(&view.machine).filter(|l| l.list.is_some()) else { return };
    let bar = Rect::new(area.x, area.y + TOP, area.w, BUTTON);
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let ready = listing.ready_count;
    let count = view.batch.checked.len();
    let checked_ready = view.batch.checked.values().filter(|item| item.ready()).count();
    let selected = count > 0;
    let mut right = bar.right();
    if selected {
        let next = view.batch.review.is_none().then(|| view.batch.next_individual(listing)).flatten();
        right = review_button(tab, bar, next) - GAP;
    }
    let mut x = filters(tab, bar, view, (listing.linked(), ready));
    if ready > checked_ready && (!selected || right - x > 260.0) {
        x = link(tab, Rect::new(x, bar.y, right - x, BUTTON), worktrees::select_ready(), Action::SelectReady);
    }
    if selected {
        x = link(tab, Rect::new(x, bar.y, right - x, BUTTON), words::clear(), Action::Clear);
        let hidden = count - checked_ready;
        let selection = if view.batch.ready_only && hidden > 0 {
            worktrees::selected_hidden(count as u64, Theirs::number(hidden))
        } else {
            worktrees::selected(count as u64)
        };
        let words = tab.c.look.show(words::joined(selection, view.batch.total()));
        let style = Type { face: Face::UiMedium, size: z.small, colour: ui.secondary };
        let left = x.max(right - tab.c.measure(style, words.text()) - 4.0);
        tab.c.fitted_shown(Rect::new(left, bar.y, right - left, BUTTON), style, words);
    }
    tab.c.s.rect(Rect::new(bar.x, bar.bottom() + 9.0, bar.w, 1.0), ui.border, 0.0);
    if view.batch.ready_only && ready == 0 {
        let none = tab.c.look.show(worktrees::none_ready());
        tab.c.fitted_shown(
            Rect::new(bar.x, bar.bottom() + 24.0, bar.w, BUTTON),
            Type { face: Face::Ui, size: z.base, colour: ui.muted },
            none,
        );
    }
}

fn filters(tab: &mut Tab, bar: Rect, view: &View, counts: (usize, usize)) -> f32 {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let mut x = bar.x;
    let shown = [(Action::All, worktrees::all(), counts.0), (Action::Ready, worktrees::ready(), counts.1)];
    for (action, label, count) in shown {
        let active = (action == Action::Ready) == view.batch.ready_only;
        let hit = Hit::Batch(action);
        let words = tab.c.look.show(worktrees::filter(label.clone(), count as u64));
        let set = Type { face: Face::UiSemibold, size: z.small, colour: if active { ui.text } else { ui.secondary } };
        let width = tab.c.measure(set, words.text()) + 2.0 * PAD;
        let r = Rect::new(x, bar.y, width, bar.h);
        let fill = if active {
            over(ui.accent.with_alpha(0.18), ui.pane)
        } else if tab.hovered(&hit) {
            ui.selected
        } else {
            over(ui.text.with_alpha(0.05), ui.pane)
        };
        tab.c.s.rect(r, fill, r.h / 2.0);
        tab.c.text(Rect::new(x + PAD, r.y, 0.0, r.h), set, words);
        let target = tab.target(hit);
        tab.c.s.hit_area(r, target, tab.c.look.show(label));
        x = r.right() + 3.0;
    }
    x + GAP
}

fn link(tab: &mut Tab, room: Rect, label: Message, action: Action) -> f32 {
    let hit = Hit::Batch(action);
    let ui = tab.c.ui();
    let colour = if tab.hovered(&hit) { ui.accent } else { ui.secondary };
    let set = Type { face: Face::UiMedium, size: Sizes::of(tab.c.look).small, colour };
    let label = tab.c.look.show(label);
    let width = tab.c.measure(set, label.text());
    if room.w < width {
        return room.x;
    }
    tab.c.text(room, set, label.clone());
    let target = tab.target(hit);
    tab.c.s.hit_area(Rect::new(room.x, room.y, width, room.h), target, label);
    room.x + width + GAP * 2.0
}

pub(super) fn review_button(tab: &mut Tab, bar: Rect, next: Option<Individual>) -> f32 {
    let ui = tab.c.ui();
    let (action, label) = match next {
        Some(item) => (Action::Individual(item), worktrees::review_next()),
        None => (Action::Review, worktrees::review_cleanup()),
    };
    let words = if bar.w < 480.0 && action == Action::Review { worktrees::review() } else { label.clone() };
    let (words, label) = (tab.c.look.show(words), tab.c.look.show(label));
    let hit = Hit::Batch(action);
    let set = Type { face: Face::UiSemibold, size: Sizes::of(tab.c.look).small, colour: ui.text_on_accent };
    let width = tab.c.measure(set, words.text()) + 2.0 * PAD;
    let r = Rect::new(bar.right() - width, bar.y, width, bar.h);
    let fill = if tab.hovered(&hit) { over(ui.text.with_alpha(0.12), ui.accent) } else { ui.accent };
    tab.c.s.rect(r, fill, r.h / 2.0);
    tab.c.text(Rect::new(r.x + PAD, r.y, 0.0, r.h), set, words);
    let target = tab.target(hit);
    tab.c.s.hit_area(r, target, label);
    r.x
}
