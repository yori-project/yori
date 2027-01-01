//! What fits in a narrow pane's bar: a title wider than the room left for
//! it shortens first, down to [`TITLE_LEAST_SHARE`] of the bar, and only
//! then do pieces drop whole in [`DROP_ORDER`].

use super::{DROP_ORDER, Piece, TITLE_LEAST_SHARE};

/// How wide each piece of a bar is, as the UI measured it: the gaps
/// between pieces included in each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Widths {
    /// What never drops: the padding, the icon, the state dot, close, and
    /// who drives.
    pub fixed: f32,
    /// The title, whole.
    pub title: f32,
    /// The note, whole (0 for none).
    pub note: f32,
    /// Each piece that can drop, and its width (0, or left out, for one not there).
    pub pieces: Vec<(Piece, f32)>,
    /// Keep [`Piece::Mic`] pinned (never drop in narrow panes while live, M10i Q3).
    pub pin_mic: bool,
}

/// What fits in a bar of `room` pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    /// The pieces shown.
    pub shown: Vec<Piece>,
    /// The pieces left out, in the order they dropped (only those there to drop).
    pub dropped: Vec<Piece>,
    /// The room left for the title and the note, which shorten in it:
    /// the title first, to [`TITLE_LEAST`](super::TITLE_LEAST) characters, then the note.
    pub text: f32,
}

/// Fit the bar's pieces into `room`: a title wider than the room left for
/// it shortens first, down to [`TITLE_LEAST_SHARE`] of `room` (never
/// wider than the title itself), and only once it would be pushed below
/// that share do pieces drop whole in [`DROP_ORDER`]. Dropping
/// [`Piece::QuickActionsInline`] leaves [`Piece::QuickActionsMenu`] behind
/// when the caller gave it a positive width, and that menu trigger can drop
/// later in [`DROP_ORDER`]. Whatever remains is `text`, in which the title
/// and the note shorten.
pub fn fit(widths: &Widths, room: f32) -> Fit {
    fit_in_order(widths, room, &DROP_ORDER)
}

pub(crate) fn fit_in_order(widths: &Widths, room: f32, order: &[Piece]) -> Fit {
    let width_of = |p: Piece| widths.pieces.iter().find(|(q, _)| *q == p).map(|(_, w)| *w).unwrap_or(0.0);
    let (inline_w, menu_w) = (width_of(Piece::QuickActionsInline), width_of(Piece::QuickActionsMenu));
    // Only fold inline quick actions into the `⚡` menu when the menu is
    // actually narrower (2+ actions); a single button stays inline until the
    // menu's own turn in `DROP_ORDER`.
    let folds_to_menu = inline_w > menu_w && menu_w > 0.0;
    let mut shown: Vec<Piece> = widths
        .pieces
        .iter()
        .filter(|(p, w)| *w > 0.0 && !(inline_w > 0.0 && *p == Piece::QuickActionsMenu))
        .map(|(p, _)| *p)
        .collect();
    let mut dropped = Vec::new();
    let used = |shown: &[Piece]| widths.fixed + shown.iter().map(|p| width_of(*p)).sum::<f32>();
    let title_floor = widths.title.min(room.max(0.0) * TITLE_LEAST_SHARE);
    for &piece in order {
        if used(&shown) + title_floor + widths.note <= room {
            break;
        }
        let Some(target) = drop_target(piece, folds_to_menu, inline_w > 0.0, menu_w > 0.0, widths.pin_mic) else {
            continue;
        };
        if let Some(i) = shown.iter().position(|p| *p == target) {
            shown.remove(i);
            dropped.push(target);
            if target == Piece::QuickActionsInline && folds_to_menu {
                shown.push(Piece::QuickActionsMenu);
            }
        }
    }
    Fit { text: (room - used(&shown)).max(0.0), shown, dropped }
}

fn drop_target(piece: Piece, folds_to_menu: bool, has_inline: bool, has_menu: bool, pin_mic: bool) -> Option<Piece> {
    match piece {
        Piece::Mic if pin_mic => None,
        Piece::QuickActionsInline if !folds_to_menu && has_menu => None,
        Piece::QuickActionsMenu if !folds_to_menu && has_inline => Some(Piece::QuickActionsInline),
        other => Some(other),
    }
}
