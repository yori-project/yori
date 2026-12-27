//! A quick action dragged: held, moved, let go. A closed group it rests on
//! opens, and the page scrolls while it rests at an edge.

mod aim;
mod ghost;

use super::Hit;
use crate::model::quick_actions::{Landing, Lifted, Placed, QuickActions, RowAt, Slot, Surface};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{QuickOp, QuickPanel};
use crate::ui::App;
use crate::ui::drag::Drag;
pub(super) use aim::Verdict;
use aim::{Field, judge};
pub(super) use ghost::draw as draw_ghost;
use std::time::{Duration, Instant};

/// How far the pointer moves before what it holds is dragged.
const LIFT: f32 = 4.0;
/// How long a drag rests on a closed group before it opens.
const SPRING: Duration = Duration::from_millis(550);
/// How near the view's top or foot a drag scrolls it, how long it rests there
/// first, and the most it scrolls by a frame.
const SCROLL_EDGE: f32 = 40.0;
const SCROLL_WAIT: Duration = Duration::from_millis(350);
const SCROLL_MOST: f32 = 14.0;
/// The id a group has in the picture of what a drag would make.
const FORESEEN: &str = "~foreseen";

/// A quick action held.
#[derive(Debug, Clone)]
pub(in crate::ui) struct QuickDrag {
    /// The surface it is dragged on.
    surface: Surface,
    /// What it is.
    pub(super) lifted: Lifted,
    /// Where it was pressed.
    from: (f32, f32),
    /// Whether it has moved, and so is dragged.
    moved: bool,
    /// What letting it go now means.
    verdict: Verdict,
    /// The closed group it rests on, and since when.
    resting: Option<(String, Instant)>,
    /// When the page next scrolls, while it is at the view's top or foot.
    scrolls: Option<Instant>,
}

impl QuickDrag {
    /// Whether it is dragged, not only pressed.
    pub fn moved(&self) -> bool {
        self.moved
    }

    /// It as `state` has it: what is dragged, and what letting it go does.
    fn automation_view(&self, w: &Workspace) -> serde_json::Value {
        serde_json::json!({"kind": "quick_action", "id": self.lifted.placed().word(), "says": self.words(w)})
    }

    /// What letting it go now means.
    pub(super) fn verdict(&self) -> &Verdict {
        &self.verdict
    }

    /// Whether `row` is what is dragged.
    pub(super) fn lifts(&self, row: &RowAt) -> bool {
        self.lifted.row() == Some(row)
    }

    /// The group it would go into.
    pub(super) fn group_entered(&self) -> Option<&str> {
        match &self.verdict {
            Verdict::Goes(aim) => match &aim.landing {
                Landing::At(slot) => slot.parent.as_deref(),
                _ => None,
            },
            _ => None,
        }
    }

    /// The quick actions of `w` as they would be, let go now.
    pub(super) fn foreseen(&self, w: &Workspace) -> QuickActions {
        let mut all = w.quick_actions.file.clone();
        if let Verdict::Goes(aim) = &self.verdict {
            let landed = all.land(self.surface, &self.lifted, &aim.landing, FORESEEN);
            debug_assert!(landed.is_ok(), "judged to go there");
        }
        all
    }

    /// What letting it go now does, in words.
    pub(super) fn words(&self, w: &Workspace) -> String {
        match &self.verdict {
            Verdict::Nowhere => "Let go to cancel".into(),
            Verdict::Stays => "Stays here".into(),
            Verdict::Refused(_, why) => why.words(),
            Verdict::Goes(aim) => self.landing_words(w, &aim.landing),
        }
    }

    fn landing_words(&self, w: &Workspace, landing: &Landing) -> String {
        let file = &w.quick_actions.file;
        let from = self.lifted.row().map(|r| r.parent.as_deref());
        match landing {
            Landing::Away => format!("Remove from {}", file.place_name(self.surface, from.flatten())),
            Landing::Onto(target) => format!("New group with {}", w.quick_item(file, target).name),
            Landing::At(slot) => self.slot_words(w, slot, from.flatten()),
        }
    }

    fn slot_words(&self, w: &Workspace, slot: &Slot, from: Option<&str>) -> String {
        let file = &w.quick_actions.file;
        let (list, parent) = (file.items(self.surface, slot.parent.as_deref()), slot.parent.as_deref());
        let before = list.iter().take(slot.index).rfind(|p| *p != self.lifted.placed() || from != parent);
        let spot = match before {
            None => "first".into(),
            Some(Placed::Action(handle)) if parent.is_none() && from == Some(handle) => "just below it".into(),
            Some(p) => format!("after {}", w.quick_item(file, p).name),
        };
        let group = |handle| file.place_name(self.surface, Some(handle));
        match (parent, from) {
            (Some(into), _) if parent != from => format!("Into {}, {spot}", group(into)),
            (None, Some(out)) => format!("Out of {}, {spot}", group(out)),
            _ => match before {
                None => "First".into(),
                Some(p) => format!("After {}", w.quick_item(file, p).name),
            },
        }
    }
}

impl App {
    /// `lifted` was pressed at `from`: a click, or the start of a drag.
    pub(super) fn hold_quick_action(&mut self, lifted: Lifted, from: (f32, f32)) {
        let surface = self.workspace.quick_actions.surface;
        let held =
            QuickDrag { surface, lifted, from, moved: false, verdict: Verdict::Nowhere, resting: None, scrolls: None };
        self.ui_mut().drag = Some(Drag::QuickAction(Box::new(held)));
    }

    /// What is held moved to `(x, y)`.
    pub(in crate::ui) fn quick_action_dragged(&mut self, x: f32, y: f32) {
        // Beside no list there is nowhere to drag to.
        if self.ui().scene.quick_actions.as_ref().is_none_or(|drawn| drawn.list.is_none()) {
            return;
        }
        let Some(Drag::QuickAction(held)) = &mut self.ui_mut().drag else { return };
        if !held.moved && (x - held.from.0).hypot(y - held.from.1) <= LIFT {
            return;
        }
        held.moved = true;
        self.workspace.quick_actions.menu = None;
        self.aim_quick_drag();
        self.redraw();
    }

    /// Judge the drag anew, where the pointer is over what is drawn.
    fn aim_quick_drag(&mut self) {
        let at = self.ui().pointer;
        let Some(Drag::QuickAction(mut held)) = self.ui_mut().drag.take() else { return };
        let file = &self.workspace.quick_actions.file;
        let drawn = self.ui().scene.quick_actions.as_ref();
        if let Some((list, panel)) = drawn.and_then(|d| Some((d.list.as_ref()?, d.panel))) {
            held.verdict = judge(Field { list, panel }, file, held.surface, &held.lifted, at);
        }
        let on = match &held.verdict {
            Verdict::Goes(aim) => aim.closed_group().map(str::to_string),
            _ => None,
        };
        if held.resting.as_ref().map(|(group, _)| group) != on.as_ref() {
            held.resting = on.map(|group| (group, Instant::now()));
        }
        self.ui_mut().drag = Some(Drag::QuickAction(held));
    }

    /// What was held is let go: a click selects or adds it, a drag puts it
    /// where it says.
    pub(in crate::ui) fn quick_action_let_go(&mut self, held: QuickDrag) {
        self.redraw();
        if !held.moved {
            return match held.lifted {
                Lifted::Row(row) => self.workspace.show_quick_panel(QuickPanel::Row(row)),
                Lifted::Added(placed) => self.workspace.add_from_quick_library(placed),
            };
        }
        match held.verdict {
            Verdict::Nowhere | Verdict::Stays => {}
            Verdict::Refused(_, why) => self.workspace.refuse_quick_drop(&why),
            Verdict::Goes(aim) => {
                let (surface, lifted, landing) = (held.surface, held.lifted, aim.landing);
                self.workspace.quick_action_op(QuickOp::Land { surface, lifted, landing });
            }
        }
    }

    /// Escape while a quick action is dragged: it goes back. Whether one was.
    pub(super) fn cancel_quick_drag(&mut self) -> bool {
        let dragging = self.drags_quick_action();
        if dragging {
            self.ui_mut().drag = None;
            self.redraw();
        }
        dragging
    }

    /// Whether a quick action is dragged.
    pub(in crate::ui) fn drags_quick_action(&self) -> bool {
        matches!(&self.ui().drag, Some(Drag::QuickAction(held)) if held.moved)
    }

    /// The quick action dragged, as `state` has it; null while none is.
    pub(in crate::ui) fn quick_drag_view(&self) -> serde_json::Value {
        match &self.ui().drag {
            Some(Drag::QuickAction(held)) if held.moved => held.automation_view(&self.workspace),
            _ => serde_json::Value::Null,
        }
    }

    /// What Settings → Quick actions does as time passes, and when next: what
    /// was last said goes, and a drag at rest acts.
    pub(in crate::ui) fn quick_actions_turn(&mut self, now: Instant) -> Option<Instant> {
        let said = self.workspace.quick_actions.said_until;
        if said.is_some_and(|until| until <= now) {
            self.workspace.quick_actions.unsay();
            self.redraw();
        }
        let said = self.workspace.quick_actions.said_until;
        [said, self.quick_drag_turn(now)].into_iter().flatten().min()
    }

    /// What a resting drag does as time passes, and when next: a closed group
    /// under it opens, and the page scrolls at its edges.
    fn quick_drag_turn(&mut self, now: Instant) -> Option<Instant> {
        let (push, refresh) = (self.quick_edge_push(), self.refresh);
        let Some(Drag::QuickAction(held)) = &mut self.ui_mut().drag else { return None };
        if !held.moved {
            return None;
        }
        let scrolls = (push != 0.0).then(|| held.scrolls.unwrap_or(now + SCROLL_WAIT));
        let scroll_now = scrolls.is_some_and(|at| at <= now);
        held.scrolls = if scroll_now { Some(now + refresh) } else { scrolls };
        let next_scroll = held.scrolls;
        let opens = held.resting.as_ref().map(|(_, since)| *since + SPRING);
        if opens.is_some_and(|at| at <= now)
            && let Some((group, _)) = held.resting.take()
        {
            self.workspace.quick_actions.shut.remove(&group);
            self.redrawn_under_quick_drag();
        }
        let more = !scroll_now || self.scroll_under_quick_drag(push);
        [next_scroll.filter(|_| more), opens.filter(|at| *at > now)].into_iter().flatten().min()
    }

    /// How far beyond the view's edge zone the pointer is: up for less than 0.
    fn quick_edge_push(&self) -> f32 {
        let Some(view) = self.ui().scene.quick_actions.as_ref().map(|d| d.view) else { return 0.0 };
        let y = self.ui().pointer.1;
        let (top, foot) = (view.y + SCROLL_EDGE, view.bottom() - SCROLL_EDGE);
        (y - top).min(0.0) + (y - foot).max(0.0)
    }

    fn scroll_under_quick_drag(&mut self, push: f32) -> bool {
        let was = self.workspace.settings_scroll;
        let to = was + (push / 5.0).clamp(-SCROLL_MOST, SCROLL_MOST);
        self.workspace.settings_scroll = to.clamp(0.0, self.workspace.settings_most);
        let moved = self.workspace.settings_scroll != was;
        if moved {
            self.redrawn_under_quick_drag();
        }
        moved
    }

    /// The list moved under a drag that rests: it aims at what is there now.
    fn redrawn_under_quick_drag(&mut self) {
        self.rebuild();
        self.aim_quick_drag();
        self.redraw();
    }

    /// Whether `hit` can be dragged from where it is.
    pub(super) fn held_by(hit: &Hit) -> Option<Lifted> {
        match hit {
            Hit::Row(row) => Some(Lifted::Row(row.clone())),
            Hit::Library(placed) => Some(Lifted::Added(placed.clone())),
            _ => None,
        }
    }
}
