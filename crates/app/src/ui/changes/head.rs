//! The head of a changes view's card: the branch button,
//! then the sync button ("↓3 ↑2", or "Publish branch") and the "⋯"
//! button that opens the git menu; under them, while there is one, the
//! small field a stash's message or a branch's new name is typed in, or
//! what the last action said, a failure with "Run in a terminal".

use super::branch_icon;
use crate::language::messages::{changes, commands, panes};
use crate::language::{Message, Said, Shown, Theirs};
use crate::model::changes::{Hit, View};
use crate::model::git_actions::{self as actions, Field, Outcome, Sync};
use crate::model::layout::{PaneId, Rect};
use crate::model::theme::Rgba;
use crate::ui::canvas::{Canvas, Type};
use crate::ui::scene::{Target, over};
use crate::ui::text::Face;

/// The buttons' height.
const ROW: f32 = 32.0;
/// A line of what the last action said.
const LINE: f32 = 18.0;
/// The most lines of it drawn: git's reason is one line, wrapped.
const OUTCOME_LINES: usize = 4;

/// The UI's text at `size` of the board's 13 px.
fn ui_type(c: &Canvas, size: f32, colour: Rgba) -> Type {
    Type { face: Face::Ui, size: size * c.look.ui_size / 13.0, colour }
}

/// Draw the head of `view` (in pane `id`) in `inner`, from its top. Where it ends.
pub(super) fn draw(c: &mut Canvas, id: PaneId, view: &View, inner: Rect) -> f32 {
    let row = Rect::new(inner.x, inner.y, inner.w, ROW);
    let mut right = menu_button(c, id, row);
    if let Some(sync) = actions::sync(view) {
        right = sync_button(c, id, &sync, Rect::new(row.x, row.y, right - 6.0 - row.x, ROW));
    }
    branch_button(c, id, view, Rect::new(row.x, row.y, right - 6.0 - row.x, ROW));
    let below = Rect::new(inner.x, row.bottom() + 8.0, inner.w, 0.0);
    match (&view.actions.field, &view.actions.outcome) {
        (Some(f), _) => field(c, id, f, below),
        (None, Some(o)) => outcome(c, id, o, below),
        (None, None) => row.bottom(),
    }
}

/// The "⋯" button at the right of `row`. Its left edge.
fn menu_button(c: &mut Canvas, id: PaneId, row: Rect) -> f32 {
    let ui = c.ui();
    let b = Rect::new(row.right() - ROW, row.y, ROW, ROW);
    let target = Target::Changes(id, Hit::Actions(actions::Hit::Menu));
    let hovered = c.look.hover.as_ref() == Some(&target);
    c.s.rect(b, if hovered { ui.selected } else { over(ui.text.with_alpha(0.1), ui.pane) }, b.h / 2.0);
    for dx in [-5.0, 0.0, 5.0] {
        c.s.dot(b.x + ROW / 2.0 + dx, b.y + ROW / 2.0, 3.0, ui.secondary);
    }
    c.s.hit_area(b, target, c.look.show(commands::git_menu()));
    b.x
}

/// The sync button at the right of `room`. Its left edge.
fn sync_button(c: &mut Canvas, id: PaneId, sync: &Sync, room: Rect) -> f32 {
    let ui = c.ui();
    let can = sync.reason.is_none();
    let set = ui_type(c, 12.0, if can { ui.text } else { ui.muted });
    let label = c.look.show(sync.label.clone());
    let w = c.measure(set, label.text()) + 20.0;
    let b = Rect::new(room.right() - w, room.y, w, ROW);
    let target = Target::Changes(id, Hit::Actions(actions::Hit::Sync));
    let hovered = can && c.look.hover.as_ref() == Some(&target);
    c.s.rect(b, if hovered { ui.selected } else { over(ui.text.with_alpha(0.1), ui.pane) }, b.h / 2.0);
    c.text(b.inset(0.0, 0.0, 0.0, 10.0), set, label.clone());
    c.s.hit_area(b, target, c.look.show(changes::sync(sync.label.clone())));
    b.x
}

/// The branch button in `b`: the branch, or what `HEAD` is on. It opens the switcher.
fn branch_button(c: &mut Canvas, id: PaneId, view: &View, b: Rect) {
    let ui = c.ui();
    let target = Target::Changes(id, Hit::Branch);
    let hovered = c.look.hover.as_ref() == Some(&target);
    c.s.rect(b, if hovered { ui.selected } else { over(ui.text.with_alpha(0.1), ui.pane) }, b.h / 2.0);
    branch_icon(c.s, b.x + 10.0 + 6.5, b.y + 16.0, 13.0, ui.text);
    let (name, switch): (Said, Message) = match view.read.as_ref().map(|r| r.status()) {
        Some(st) => match (&st.branch, &st.head) {
            (Some(b), _) => (Theirs::name(b).into(), panes::switch_branch(Theirs::name(b))),
            (None, Some(h)) => {
                let commit = Theirs::code(crate::model::git_menu::short_id(h));
                (changes::detached_at(commit).into(), commands::switch_branch())
            }
            (None, None) => (changes::no_commits().into(), commands::switch_branch()),
        },
        None if view.no_git => (changes::no_git().into(), commands::switch_branch()),
        None => (Theirs::name(&view.name).into(), commands::switch_branch()),
    };
    let set = ui_type(c, 13.0, ui.text);
    let text = b.inset(0.0, 10.0, 0.0, 10.0 + 13.0 + 8.0);
    let shown = c.look.show(name);
    let shown = c.fonts.fit_shown(set.face, set.size, shown, text.w);
    c.text(text, set, shown);
    c.s.hit_area(b, target, c.look.show(switch));
}

/// The field under the buttons, with the keyboard. Where it ends.
fn field(c: &mut Canvas, id: PaneId, field: &Field, below: Rect) -> f32 {
    let ui = c.ui();
    let b = Rect::new(below.x, below.y, below.w, 34.0);
    c.s.boxed(b, ui.field, ui.accent, 1.0, 10.0);
    let empty = field.text.is_empty();
    let set = ui_type(c, 13.0, if empty { ui.label } else { ui.text });
    let shown = match empty {
        true => c.look.show(field.purpose.hint()),
        false => c.look.show(Theirs::typed(c.fonts.fit_tail(set.face, set.size, &field.text, b.w - 20.0))),
    };
    let typed = if empty { 0.0 } else { c.measure(set, shown.text()) };
    c.text(b.inset(0.0, 0.0, 0.0, 10.0), set, shown);
    if c.look.focused {
        c.s.rect(Rect::new((b.x + 11.0 + typed).round(), b.y + 8.0, 1.5, b.h - 16.0), ui.accent, 0.0);
    }
    c.s.hit_area(b, Target::Changes(id, Hit::Actions(actions::Hit::Field)), c.look.show(field.purpose.hint()));
    b.bottom()
}

/// What the last action said, wrapped, a failure that can run in a
/// terminal with its button under it. Where it ends.
fn outcome(c: &mut Canvas, id: PaneId, outcome: &Outcome, below: Rect) -> f32 {
    let ui = c.ui();
    let set = ui_type(c, 12.0, if outcome.ok { ui.running } else { ui.needs_you_text });
    let mut line = Rect::new(below.x, below.y - 2.0, below.w, LINE);
    let lines =
        crate::ui::share::wrap_shown(c.fonts, set.face, set.size, &c.look.languages.show(&outcome.text), below.w);
    let cut = lines.len() > OUTCOME_LINES;
    for (i, text) in lines.into_iter().take(OUTCOME_LINES).enumerate() {
        let last_of_more = cut && i + 1 == OUTCOME_LINES;
        c.text(line, set, if last_of_more { with_ellipsis(text) } else { text });
        line.y += LINE;
    }
    if outcome.terminal.is_none() {
        return line.y;
    }
    let label = c.look.show(changes::run_in_terminal());
    let set = ui_type(c, 12.0, ui.secondary);
    let b = Rect::new(below.x, line.y + 4.0, c.measure(set, label.text()) + 16.0, 24.0);
    let target = Target::Changes(id, Hit::Actions(actions::Hit::RunInTerminal));
    let hovered = c.look.hover.as_ref() == Some(&target);
    c.s.rect(b, if hovered { ui.selected } else { over(ui.text.with_alpha(0.1), ui.pane) }, b.h / 2.0);
    c.text(b.inset(0.0, 0.0, 0.0, 8.0), set, label.clone());
    c.s.hit_area(b, target, label);
    b.bottom()
}

/// `line`, saying that more follows.
fn with_ellipsis(line: Shown) -> Shown {
    let longer = format!("{}…", line.text());
    line.cut_to(longer)
}
