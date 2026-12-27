//! What the person does to the quick actions in Settings, each written at
//! once: worked out against the file as it is when its turn comes, so edits
//! made while one is being written never undo each other.

use crate::model::entry_id::new_id;
use crate::model::quick_actions::{
    Action, Definition, Does, Edited, Landing, Lifted, Placed, QuickActions, Refusal, RowAt, Slot, Subject, Surface,
    Way,
};
use crate::model::workspace::Workspace;

/// One edit of the quick actions.
#[derive(Debug, Clone, PartialEq)]
pub enum QuickOp {
    /// Something is let go somewhere on `surface`.
    Land {
        /// Which surface.
        surface: Surface,
        /// What.
        lifted: Lifted,
        /// Where.
        landing: Landing,
    },
    /// `placed` goes last on `surface`, or in its group `parent`.
    Add {
        /// Which surface.
        surface: Surface,
        /// The group, if in one.
        parent: Option<String>,
        /// What.
        placed: Placed,
    },
    /// `row` moves out of its group, to just after it.
    MoveOut(Surface, RowAt),
    /// `row` moves one step, into and out of open groups on the way.
    Step(Surface, RowAt, Way),
    /// `row` goes in a new group of its own.
    Wrap(Surface, RowAt),
    /// An empty group goes last on the surface.
    NewGroup(Surface),
    /// The group's items take its place on the surface.
    Ungroup(Surface, String),
    /// `placed` is on `surface` from now on, last, or isn't.
    Show {
        /// What.
        placed: Placed,
        /// Which surface.
        surface: Surface,
        /// Whether it is there.
        on: bool,
    },
    /// What a draft is of says `definition`.
    Save {
        /// The draft's number.
        draft: u64,
        /// What it is of.
        subject: Subject,
        /// What it says.
        definition: Definition,
        /// Its name is being typed.
        typing: bool,
    },
    /// The action goes, from every surface and group.
    Delete(Action),
    /// The surface goes back to its default.
    Reset(Surface),
    /// The last edit is undone.
    Undo,
    /// The last edit undone is done again.
    Redo,
}

/// The form an edit is from.
#[derive(Debug, Clone, Copy)]
pub(in crate::model::workspace::quick_actions) struct FromForm {
    /// Its draft's number.
    pub draft: u64,
    /// Its name is being typed.
    pub typing: bool,
}

impl QuickOp {
    pub(in crate::model::workspace::quick_actions) fn form(&self) -> Option<FromForm> {
        match self {
            QuickOp::Save { draft, typing, .. } => Some(FromForm { draft: *draft, typing: *typing }),
            _ => None,
        }
    }
}

/// What an edit changes, worked out.
pub(in crate::model::workspace::quick_actions) struct Planned {
    /// The actions before and after.
    pub edited: Edited,
    /// What it did, in words.
    pub words: String,
    /// What is shown once it is written.
    pub then: Then,
}

/// What Settings shows once an edit is written.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::workspace::quick_actions) enum Then {
    /// What it did.
    Stay,
    /// The selected entry is `to` now, if it was `from`.
    Follow {
        /// What it was.
        from: RowAt,
        /// What it is.
        to: Option<RowAt>,
    },
    /// This entry, selected.
    Select(RowAt),
    /// This new group, its name ready to be typed over.
    NameGroup(RowAt),
    /// The draft of this number is of the action with this handle.
    Saved(u64, String),
}

/// An edit being worked out.
struct Planning<'a> {
    w: &'a Workspace,
    to: QuickActions,
    named: Vec<(String, String)>,
}

impl Workspace {
    /// What `op` changes now; nothing where that is as it is already, and
    /// words where it can't be.
    pub(in crate::model::workspace::quick_actions) fn plan_quick_op(
        &self,
        op: QuickOp,
    ) -> Result<Option<Planned>, String> {
        let mut planning = Planning { w: self, to: self.quick_actions.file.clone(), named: Vec::new() };
        let (words, then) = planning.make(op)?;
        let edited = Edited { from: self.quick_actions.file.clone(), to: planning.to, named: planning.named };
        Ok((edited.from != edited.to).then_some(Planned { edited, words, then }))
    }
}

type Made = Result<(String, Then), String>;

impl Planning<'_> {
    fn make(&mut self, op: QuickOp) -> Made {
        match op {
            QuickOp::Land { surface, lifted, landing } => self.land(surface, lifted, landing),
            QuickOp::Add { surface, parent, placed } => self.add(surface, parent, placed),
            QuickOp::MoveOut(surface, row) => self.move_out(surface, row),
            QuickOp::Step(surface, row, way) => self.step(surface, row, way),
            QuickOp::Wrap(surface, row) => self.wrap(surface, &row),
            QuickOp::NewGroup(surface) => self.new_group(surface),
            QuickOp::Ungroup(surface, group) => self.ungroup(surface, &group),
            QuickOp::Show { placed, surface, on } => self.show(surface, placed, on),
            op => self.make_of_action(op),
        }
    }

    fn make_of_action(&mut self, op: QuickOp) -> Made {
        match op {
            QuickOp::Save { draft, subject, definition, .. } => self.save(draft, subject, definition),
            QuickOp::Delete(action) => self.delete(&action),
            _ => unreachable!("arranges a list, or is written without being worked out"),
        }
    }

    fn move_out(&mut self, surface: Surface, row: RowAt) -> Made {
        let parent = row.parent.clone().ok_or_else(gone)?;
        let slot = self.to.after_group(surface, &parent).map_err(words)?;
        self.land(surface, Lifted::Row(row), Landing::At(slot))
    }

    fn step(&mut self, surface: Surface, row: RowAt, way: Way) -> Made {
        match self.to.step_slot(surface, &row, way, &self.w.quick_actions.shut) {
            Some(slot) => self.land(surface, Lifted::Row(row), Landing::At(slot)),
            None => Ok((String::new(), Then::Stay)),
        }
    }

    fn new_group(&mut self, surface: Surface) -> Made {
        let group = new_id()?;
        self.to.add_group(surface, &group).map_err(words)?;
        Ok(("Made a new group".into(), Then::NameGroup(RowAt::top(Placed::Action(group)))))
    }

    fn ungroup(&mut self, surface: Surface, group: &str) -> Made {
        let name = self.name(&Placed::Action(group.into()));
        self.to.ungroup(surface, group).map_err(words)?;
        Ok((format!("Ungrouped {name}"), Then::Stay))
    }

    fn land(&mut self, surface: Surface, mut lifted: Lifted, landing: Landing) -> Made {
        let name = self.name(lifted.placed());
        if let Lifted::Added(placed) = &mut lifted {
            *placed = self.with_id(placed.clone())?;
        }
        let group = new_id()?;
        let said = self.said_of(surface, &lifted, &landing, &name);
        self.to.land(surface, &lifted, &landing, &group).map_err(words)?;
        let placed = lifted.placed().clone();
        let to = match landing {
            Landing::Onto(_) => return Ok((said, Then::NameGroup(RowAt::top(Placed::Action(group))))),
            Landing::Away => None,
            Landing::At(Slot { parent, .. }) => Some(RowAt { parent, placed }),
        };
        let then = lifted.row().map_or(Then::Stay, |from| Then::Follow { from: from.clone(), to });
        Ok((said, then))
    }

    fn said_of(&self, surface: Surface, lifted: &Lifted, landing: &Landing, name: &str) -> String {
        let from = lifted.row().map(|r| r.parent.as_deref());
        match landing {
            Landing::Away => {
                format!("Removed {name} from {}", self.to.place_name(surface, from.flatten()))
            }
            Landing::Onto(target) => format!("Grouped {} and {name}", self.name(target)),
            Landing::At(slot) => {
                let verb = if from.is_some() { "Moved" } else { "Added" };
                let to = slot.parent.as_deref();
                match (from, to) {
                    (Some(from), to) if from == to => format!("{verb} {name}"),
                    (_, Some(_)) => format!("{verb} {name} into {}", self.to.place_name(surface, to)),
                    (Some(_), None) => format!("{verb} {name} out to {}", self.to.place_name(surface, None)),
                    (None, None) => format!("{verb} {name}"),
                }
            }
        }
    }

    fn add(&mut self, surface: Surface, parent: Option<String>, placed: Placed) -> Made {
        let index = self.to.items(surface, parent.as_deref()).len();
        self.land(surface, Lifted::Added(placed), Landing::At(Slot { parent, index }))
    }

    fn wrap(&mut self, surface: Surface, row: &RowAt) -> Made {
        if self.to.is_group(&row.placed) {
            return Err(Refusal::GroupInGroup.words());
        }
        let group = new_id()?;
        self.to.wrap(surface, row, &group).map_err(words)?;
        Ok((format!("Put {} in a new group", self.name(&row.placed)), group_to_name(group)))
    }

    fn show(&mut self, surface: Surface, placed: Placed, on: bool) -> Made {
        let name = self.name(&placed);
        if on {
            return self
                .add(surface, None, placed)
                .map(|_| (format!("Added {name} to {}", surface.label()), Then::Stay));
        }
        let row = RowAt::top(placed);
        self.land(surface, Lifted::Row(row), Landing::Away).map(|(words, _)| (words, Then::Stay))
    }

    fn save(&mut self, draft: u64, subject: Subject, mut definition: Definition) -> Made {
        match subject {
            Subject::New { surface, parent } => {
                let handle = self.create(definition)?;
                let placed = Placed::Action(handle);
                let (said, _) = self.add(surface, parent.clone(), placed.clone())?;
                Ok((said, Then::Select(RowAt { parent, placed })))
            }
            Subject::Direct { row, .. } => {
                let surface = self.w.quick_actions.surface;
                if !self.to.has_row(surface, &row) {
                    return Err(gone());
                }
                let said = format!("Changed {}", shown_label(&definition.label));
                let handle = self.create(definition)?;
                self.to.replace(surface, &row, Placed::Action(handle.clone()));
                Ok((said, Then::Saved(draft, handle)))
            }
            Subject::Own(was) => {
                let handle = self.id_of(&was.handle)?;
                let live = self.to.actions.iter_mut().find(|a| a.handle == handle).ok_or_else(gone)?;
                // What a group holds is changed in the list, not by its draft.
                if let (Does::Group { items, .. }, Does::Group { items: now, .. }) =
                    (&mut definition.does, &live.definition.does)
                {
                    items.clone_from(now);
                }
                let said = format!("Changed {}", shown_label(&definition.label));
                live.definition = definition;
                Ok((said, Then::Saved(draft, handle)))
            }
        }
    }

    fn create(&mut self, definition: Definition) -> Result<String, String> {
        let handle = new_id()?;
        self.to.actions.push(Action { handle: handle.clone(), definition });
        Ok(handle)
    }

    /// The deleted action has an id first, so undoing that can put it back
    /// where it was.
    fn delete(&mut self, action: &Action) -> Made {
        let handle = self.id_of(&action.handle)?;
        // Hand-written groups it leaves need an id too: without one they are
        // known by what they say, which changes.
        let placed = Placed::Action(handle.clone());
        let holds = |a: &&Action| a.definition.does.items().contains(&placed);
        let groups: Vec<String> = self.to.actions.iter().filter(holds).map(|a| a.handle.clone()).collect();
        for group in groups {
            self.id_of(&group)?;
        }
        self.to.forget(&handle);
        Ok((format!("Deleted {}", shown_label(&action.definition.label)), Then::Stay))
    }

    /// `placed` as a list can name it: a hand-written action gets an id.
    fn with_id(&mut self, placed: Placed) -> Result<Placed, String> {
        match placed {
            Placed::Action(handle) => self.id_of(&handle).map(Placed::Action),
            other => Ok(other),
        }
    }

    /// The id of the action known by `handle`, given now if it has none.
    fn id_of(&mut self, handle: &str) -> Result<String, String> {
        self.to.find(handle).ok_or_else(gone)?;
        if !handle.starts_with('~') {
            return Ok(handle.into());
        }
        let id = new_id()?;
        self.to.rename_handle(handle, &id);
        self.named.push((handle.into(), id.clone()));
        Ok(id)
    }

    fn name(&self, placed: &Placed) -> String {
        self.w.quick_item(&self.to, placed).name
    }
}

fn group_to_name(group: String) -> Then {
    Then::NameGroup(RowAt::top(Placed::Action(group)))
}

fn words(why: Refusal) -> String {
    why.words()
}

fn shown_label(label: &str) -> &str {
    if label.is_empty() { "group" } else { label }
}

fn gone() -> String {
    Refusal::Gone.words()
}
