//! The others in a session on its sidebar row and its terminals' rows:
//! three avatars in their colours, then "+N", each opening their person
//! card, or the list of the rest.

use super::icons::avatar;
use crate::language::{Said, Theirs};
use crate::model::layout::Rect;
use crate::model::machines::{MachineView, SessionView};
use crate::model::person_card::{Place, SidebarRow};
use crate::model::presence::{self, Avatar};
use crate::model::sidebar as rows;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::scene::{Look, Scene, Target, baseline};
use crate::ui::text::{Face, Fonts};

/// An avatar's size on a row.
const SIZE: f32 = 16.0;
/// How far each avatar after the first is drawn from the one before.
const STEP: f32 = 11.0;

/// The others in a session, as a row draws them.
pub(super) struct RowPeople {
    people: Vec<Avatar>,
    machine: crate::model::machines::MachineId,
    session: yori_client::SessionId,
    /// Which of the session's rows draws them.
    row: SidebarRow,
}

/// How a row draws them: its rect, the ring's colour (the row's), the
/// "+N" colour, the row's strength and the small text size.
pub(super) struct RowLook {
    pub row: Rect,
    pub ring: Rgba,
    pub label: Rgba,
    pub alpha: f32,
    pub small: f32,
}

/// What a row's people answer a click at: pushed after the row's own, so
/// they win over it.
pub(super) type Hits = Vec<(Rect, Target, Said)>;

impl RowPeople {
    /// The others in `session` on `m`, as `w` has them, on its `row`.
    pub(super) fn of(w: &Workspace, m: &MachineView, session: &SessionView, row: SidebarRow) -> RowPeople {
        let people = presence::others_in(session, &m.id, w.machines.local_id());
        RowPeople { people, machine: m.id.clone(), session: session.id.clone(), row }
    }

    /// Nobody: a row that says its state in words instead.
    pub(super) fn none(m: &MachineView, session: &SessionView, row: SidebarRow) -> RowPeople {
        RowPeople { people: Vec::new(), machine: m.id.clone(), session: session.id.clone(), row }
    }

    /// The room they take at the row's right, with the gap before them;
    /// none for nobody.
    pub(super) fn width(&self, fonts: &mut Fonts, small: f32) -> f32 {
        let shown = self.drawn().len();
        if shown == 0 {
            return 0.0;
        }
        let plus = self.plus().map_or(0.0, |t| fonts.measure(Face::Ui, small, &t) + 4.0);
        SIZE + STEP * (shown as f32 - 1.0) + plus + 8.0
    }

    /// Draw them at the row's right end: "+N" last, the avatars before it.
    pub(super) fn draw(&self, s: &mut Scene, look: &Look, fonts: &mut Fonts, at: &RowLook) -> Hits {
        let mut hits = Hits::new();
        let drawn = self.drawn();
        if drawn.is_empty() {
            return hits;
        }
        let mut right = at.row.right() - 6.0;
        if let Some(plus) = self.plus() {
            let mw = fonts.measure(Face::Ui, at.small, &plus);
            let b = baseline(fonts, Face::Ui, at.small, at.row.y, rows::ROW);
            super::text(
                s,
                right - mw,
                b,
                Face::Ui,
                at.small,
                at.label.with_alpha(at.alpha),
                look.show(Theirs::number(plus)),
            );
            let more = Place::SessionMore {
                machine: self.machine.clone(),
                session: self.session.clone(),
                row: self.row.clone(),
            };
            let past = presence::and_more(&self.people[drawn.len()..]);
            hits.push((Rect::new(right - mw - 2.0, at.row.y, mw + 4.0, rows::ROW), Target::Person(more), past));
            right -= mw + 4.0;
        }
        let mut x = right - SIZE - STEP * (drawn.len() as f32 - 1.0);
        for a in drawn {
            let place = Rect::new(x, at.row.y + (rows::ROW - SIZE) / 2.0, SIZE, SIZE);
            avatar(s, look, fonts, a, place, at.ring, at.alpha);
            if let Some(key) = a.key {
                let (machine, session, row) = (self.machine.clone(), self.session.clone(), self.row.clone());
                let of = Place::Session { machine, session, row, key };
                hits.push((place, Target::Person(of), a.tooltip()));
            }
            x += STEP;
        }
        hits
    }

    fn drawn(&self) -> &[Avatar] {
        &self.people[..self.people.len().min(presence::DRAWN)]
    }

    fn plus(&self) -> Option<String> {
        let past = self.people.len() - self.drawn().len();
        (past > 0).then(|| format!("+{past}"))
    }
}

/// Push a row's people's hits, after the row's own.
pub(super) fn push_hits(s: &mut Scene, look: &Look, hits: Hits) {
    for (rect, target, label) in hits {
        s.hit_area(rect, target, look.show(label));
    }
}
