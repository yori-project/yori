//! The worktrees tab's list: a line saying how
//! many there are and when its machine searched, then each repository's
//! heading with its worktrees under it, each a card as wide as the list
//! ([`super::card`]), initially biggest first. Only visible rows are drawn.

use super::super::canvas::Type;
use super::super::changes::sizes::Sizes;
use super::super::files::folder_icon;
use super::super::scene::Item;
use super::super::text::Face;
use super::{Tab, card};
use crate::language::messages::worktrees;
use crate::language::{Said, Theirs};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::model::worktrees::Hit;
use crate::model::worktrees::rows::{CARD, REPOSITORY, Row, heading_words};
use crate::model::worktrees::view::View;
use std::time::Instant;

/// The list's rows in `body`.
pub(super) fn draw(tab: &mut Tab, w: &Workspace, view: &View, body: Rect) {
    tab.c.s.items.push(Item::Clip(Some(body)));
    let mut y = body.y;
    for row in w.worktrees_rows(tab.pane).iter().skip(view.scroll) {
        if y > body.bottom() {
            break;
        }
        match row {
            Row::Repository { .. } => repository(tab, row, Rect::new(body.x, y, body.w, REPOSITORY)),
            Row::Worktree(line) => card::draw(tab, (w, view), line, Rect::new(body.x, y, body.w, CARD)),
        }
        y += row.height();
    }
    tab.c.s.items.push(Item::Clip(None));
}

/// The tab's title, and under it what the last removal did, why the
/// worktrees couldn't be listed, or how many there are and when they were
/// searched; at the top of `area`.
pub(super) fn heading(tab: &mut Tab, w: &Workspace, view: &View, area: Rect) {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let listing = w.worktrees.listings.get(&view.machine);
    let summary = listing.and_then(|l| l.summary(Instant::now()));
    let machine = || Theirs::name(&view.machine_name);
    let (words, colour): (Said, Rgba) = match (&view.said, listing.and_then(|l| l.problem.as_ref()), summary) {
        (Some(said), _, _) => (said.clone(), ui.running),
        (None, Some(problem), _) => (worktrees::cant_list(problem.clone()).into(), ui.needs_you_text),
        (None, None, Some(summary)) => (summary.into(), ui.muted),
        (None, None, None) => (worktrees::listing(machine()).into(), ui.label),
    };
    let (title, words) = (tab.c.look.show(worktrees::on_machine(machine())), tab.c.look.show(words));
    let title_size = (tab.c.look.ui_size * 20.0 / 13.0).round();
    tab.c.fitted_shown(
        Rect::new(area.x, area.y + TITLE_TOP, area.w, TITLE),
        Type { face: Face::UiSemibold, size: title_size, colour: ui.text },
        title,
    );
    tab.c.fitted_shown(
        Rect::new(area.x, area.y + TITLE_TOP + TITLE, area.w, SUMMARY),
        Type { face: Face::Ui, size: z.small, colour },
        words,
    );
}

/// The title's line, and the pane's padding above it.
const TITLE_TOP: f32 = 18.0;
const TITLE: f32 = 30.0;
/// The summary's line under the title.
const SUMMARY: f32 = 20.0;

/// A repository's heading (its name, "bare", its path, and at the right
/// how many worktrees it has and the disk they use).
fn repository(tab: &mut Tab, heading: &Row, row: Rect) {
    let Row::Repository { path, name, bare, worktrees: linked, size } = heading else { return };
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    folder_icon(tab.c.s, row.x + 6.0, row.y + (row.h - 12.0) / 2.0, 12.0, ui.label);
    let line = (row.y, row.h);
    let small = Type { face: Face::Ui, size: z.small, colour: ui.muted };
    let total = tab.c.look.show(heading_words(*linked, *size));
    let total_x = row.right() - 6.0 - tab.c.measure(small, total.text());
    tab.c.text(Rect::new(total_x, line.0, 0.0, line.1), small, total);
    let named = tab.c.look.show(Theirs::name(name));
    let mut x = tab.c.fitted_shown(
        Rect::new(row.x + 26.0, line.0, (total_x - row.x - 26.0) * 0.6, line.1),
        Type { face: Face::UiSemibold, size: z.base, colour: ui.text },
        named,
    );
    if *bare {
        let bare = tab.c.look.show(worktrees::bare());
        x = tab.c.text(
            Rect::new(x + 8.0, line.0, 0.0, line.1),
            Type { face: Face::Ui, size: z.label, colour: ui.label },
            bare,
        );
    }
    let whole = tab.c.look.show(Theirs::path(path.display().to_string()));
    let room = Rect::new(x + 10.0, line.0, (total_x - x - 22.0).max(0.0), line.1);
    let set = Type { face: Face::Mono, size: z.mono_small, colour: ui.label };
    let shown = tab.c.fonts.fit_shown(set.face, set.size, whole.clone(), room.w);
    if shown.is_cut() {
        let target = tab.target(Hit::Repository(path.clone()));
        tab.c.s.hit_area(room, target, whole);
    }
    tab.c.text(room, set, shown);
}
