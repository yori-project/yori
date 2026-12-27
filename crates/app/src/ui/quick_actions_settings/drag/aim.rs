//! What letting go of a quick action somewhere means, from the list as it is
//! drawn: the list never moves under the pointer.

use super::super::list::layout::{Block, Kids, ListLayout};
use crate::model::layout::Rect;
use crate::model::quick_actions::{Landing, Lifted, Placed, QuickActions, Refusal, Slot, Surface};

/// How much of a row's height, at its top and its bottom, is before and after
/// it; the rest is the row itself.
const EDGE: f32 = 0.25;
/// How far beyond the list still aims at it: left, right, above and below.
const AROUND: (f32, f32, f32, f32) = (60.0, 10.0, 50.0, 80.0);
/// How far down "Add an action" is still in its group.
const IN_GROUP: f32 = 0.6;

/// Where a quick action would go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) struct Aim {
    /// Where.
    pub landing: Landing,
    /// Whether that is a closed group as a whole, not a gap that can be seen.
    pub whole: bool,
}

/// An aim, judged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum Verdict {
    /// Nowhere: letting go changes nothing.
    Nowhere,
    /// Where it is already.
    Stays,
    /// It can't go there.
    Refused(Aim, Refusal),
    /// It goes there.
    Goes(Aim),
}

/// What is aimed at: the list and the panel beside it, as drawn.
#[derive(Clone, Copy)]
pub(in crate::ui) struct Field<'a> {
    pub list: &'a ListLayout,
    /// The panel, where it is beside the list.
    pub panel: Option<Rect>,
}

/// What letting `lifted` go at `at` means.
pub(in crate::ui) fn judge(
    field: Field,
    file: &QuickActions,
    surface: Surface,
    lifted: &Lifted,
    at: (f32, f32),
) -> Verdict {
    let Some(aim) = aim(field, file, surface, lifted, at) else { return Verdict::Nowhere };
    if let Some(why) = file.why_not_land(surface, lifted, &aim.landing) {
        return Verdict::Refused(aim, why);
    }
    if matches!(&aim.landing, Landing::At(slot) if file.stays_at(surface, lifted, slot)) {
        return Verdict::Stays;
    }
    Verdict::Goes(aim)
}

fn aim(field: Field, file: &QuickActions, surface: Surface, lifted: &Lifted, (x, y): (f32, f32)) -> Option<Aim> {
    if field.panel.is_some_and(|p| p.contains(x, y)) {
        return lifted.row().map(|_| Aim { landing: Landing::Away, whole: false });
    }
    let (area, (left, right, above, below)) = (field.list.area, AROUND);
    let near = Rect::new(area.x - left, area.y - above, area.w + left + right, area.h + above + below);
    if !near.contains(x, y) {
        return None;
    }
    let whole_group = file.is_group(lifted.placed());
    let own = lifted.row().filter(|r| r.parent.is_none()).and_then(|r| file.index_of(surface, r));
    let over = field.list.blocks.iter().enumerate().find(|(_, b)| y <= b.rect.bottom());
    Some(match over {
        None => gap(None, field.list.blocks.len()),
        Some((i, block)) if y < block.rect.y => gap(None, i),
        Some((i, block)) if whole_group => gap(None, i + usize::from(y >= middle(block.rect))),
        Some((i, block)) => over_block(block, i, y, own == Some(i)),
    })
}

fn over_block(block: &Block, i: usize, y: f32, own: bool) -> Aim {
    let edge = block.head.h * EDGE;
    if y < block.head.y + edge {
        return gap(None, i);
    }
    if let (Some(handle), Some(kids)) = (block.group_handle(), &block.kids) {
        return over_open_group(handle, kids, block.head, i, y);
    }
    if y > block.head.bottom() - edge {
        return gap(None, i + 1);
    }
    match block.group_handle() {
        Some(handle) => Aim { whole: true, ..gap(Some(handle), usize::MAX) },
        None if own => gap(None, i),
        None => Aim { landing: Landing::Onto(block.placed.clone()), whole: false },
    }
}

fn over_open_group(handle: &str, kids: &Kids, head: Rect, i: usize, y: f32) -> Aim {
    if y <= head.bottom() {
        return gap(Some(handle), 0);
    }
    if let Some(before) = kids.rows.iter().position(|(_, row)| y < middle(*row)) {
        return gap(Some(handle), before);
    }
    if y < kids.foot.y + kids.foot.h * IN_GROUP { gap(Some(handle), kids.rows.len()) } else { gap(None, i + 1) }
}

fn gap(parent: Option<&str>, index: usize) -> Aim {
    Aim { landing: Landing::At(Slot { parent: parent.map(str::to_string), index }), whole: false }
}

fn middle(r: Rect) -> f32 {
    r.y + r.h / 2.0
}

impl Aim {
    /// The closed group it is, as a whole.
    pub fn closed_group(&self) -> Option<&str> {
        match &self.landing {
            Landing::At(slot) if self.whole => slot.parent.as_deref(),
            _ => None,
        }
    }

    /// The entry the action goes together with or into, as a whole: what is
    /// ringed.
    pub fn ringed(&self) -> Option<Placed> {
        match &self.landing {
            Landing::Onto(target) => Some(target.clone()),
            _ => self.closed_group().map(|g| Placed::Action(g.into())),
        }
    }
}

#[cfg(test)]
mod tests;
