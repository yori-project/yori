//! The worktrees icon on a machine's row in the sidebar: the branch icon the
//! tab's own strip has, with how many linked worktrees the machine has beside
//! it, left of the row's folders and terminal buttons. A click opens the
//! machine's worktrees tab.

use super::super::changes::branch_icon;
use super::super::scene::{Item, Look, Scene, Target, baseline};
use super::super::text::{Face, Fonts};
use crate::language::Theirs;
use crate::language::messages::worktrees;
use crate::model::layout::Rect;
use crate::model::machines::MachineView;

/// The buttons' side on a machine's row, as its folders and terminal
/// buttons'.
const BUTTON: f32 = 22.0;

/// Draw `machine`'s worktrees button, counting `count`, in a row's
/// buttons, its right edge at `right` and centred on `mid`: its rect.
pub(in super::super) fn icon(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    (machine, count): (&MachineView, usize),
    (right, mid): (f32, f32),
) -> Rect {
    let ui = &look.theme.ui;
    let small = super::super::sidebar::text_size(look) * 11.0 / 13.0;
    let count = count.to_string();
    // The icon in a button's square, then its count, 3 px from each.
    let width = BUTTON + fonts.measure(Face::Ui, small, &count) + 3.0;
    let b = Rect::new(right - width, mid - BUTTON / 2.0, width, BUTTON);
    let target = Target::MachineWorktrees(machine.id.clone());
    let hovered = look.hover.as_ref() == Some(&target);
    if hovered {
        s.rect(b, ui.selected, 5.0);
    }
    let colour = if hovered { ui.text } else { ui.label };
    branch_icon(s, b.x + BUTTON / 2.0, mid, 12.0, colour);
    let baseline = baseline(fonts, Face::Ui, small, b.y, b.h);
    s.items.push(Item::Text {
        x: b.x + BUTTON - 2.0,
        baseline,
        face: Face::Ui,
        size: small,
        spacing: 0.0,
        colour,
        text: look.show(Theirs::number(count)),
    });
    s.hit_area(b, target, look.show(worktrees::on_machine(Theirs::name(&machine.name))));
    b
}
