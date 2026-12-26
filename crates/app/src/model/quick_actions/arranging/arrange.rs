//! What each surface shows, put in another order: an entry placed, moved into
//! or out of a group, put together with another, or taken off. Pure edits of
//! one [`QuickActions`] value, so what a drag would do is shown with the very
//! rules that do it.

use crate::model::quick_actions::{
    Action, ActionKind, ChosenIcon, Definition, Does, Glyph, MAX_PLACED, Machines, Placed, QuickActions, Refusal,
    Surface, Tint,
};

/// The name of a group made of different kinds of action, or of none.
pub const NEW_GROUP: &str = "New group";

/// One entry of a surface: at its top level, or in one of its groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowAt {
    /// The group it is in, by its handle.
    pub parent: Option<String>,
    /// What it is.
    pub placed: Placed,
}

impl RowAt {
    /// `placed` at a surface's top level.
    pub fn top(placed: Placed) -> RowAt {
        RowAt { parent: None, placed }
    }

    /// `placed` in the group known by `parent`.
    pub fn child(parent: &str, placed: Placed) -> RowAt {
        RowAt { parent: Some(parent.into()), placed }
    }
}

/// A gap between entries, where one can go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    /// The group it is in; the surface's top level for none.
    pub parent: Option<String>,
    /// How many entries are before it, in the list as it is.
    pub index: usize,
}

/// What is being moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lifted {
    /// An entry of the surface.
    Row(RowAt),
    /// Something that can be added to it.
    Added(Placed),
}

impl Lifted {
    /// What it is.
    pub fn placed(&self) -> &Placed {
        match self {
            Lifted::Row(row) => &row.placed,
            Lifted::Added(placed) => placed,
        }
    }

    /// Where it leaves, if it is an entry already.
    pub fn row(&self) -> Option<&RowAt> {
        match self {
            Lifted::Row(row) => Some(row),
            Lifted::Added(_) => None,
        }
    }
}

/// Where what is being moved goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    /// Between other entries.
    At(Slot),
    /// Onto a top-level entry that is no group: the two become one.
    Onto(Placed),
    /// Off the list it is in.
    Away,
}

impl QuickActions {
    /// What `surface` shows at its top level, or in its group `parent`.
    pub fn items(&self, surface: Surface, parent: Option<&str>) -> &[Placed] {
        match parent {
            None => self.surfaces.list(surface),
            Some(group) => self.find(group).map_or(&[], |a| a.definition.does.items()),
        }
    }

    /// Whether `row` is still an entry of `surface`.
    pub fn has_row(&self, surface: Surface, row: &RowAt) -> bool {
        let shown = |group: &String| self.items(surface, None).contains(&Placed::Action(group.clone()));
        row.parent.as_ref().is_none_or(shown) && self.items(surface, row.parent.as_deref()).contains(&row.placed)
    }

    /// Whether `placed` is a group.
    pub fn is_group(&self, placed: &Placed) -> bool {
        self.own(placed).is_some_and(|a| a.definition.does.is_group())
    }

    /// The person's own action `placed` names, if it is one.
    pub fn own(&self, placed: &Placed) -> Option<&Action> {
        let Placed::Action(handle) = placed else { return None };
        self.find(handle)
    }

    /// Every surface that shows `placed`, itself or in one of its groups.
    pub fn surfaces_of(&self, placed: &Placed) -> Vec<Surface> {
        let shows = |s: &Surface| {
            let list = self.surfaces.list(*s);
            list.contains(placed) || list.iter().any(|p| self.items_of(p).contains(placed))
        };
        Surface::UI_ORDER.into_iter().filter(shows).collect()
    }

    /// What is in the group `placed`; nothing for one that is none.
    pub fn items_of(&self, placed: &Placed) -> &[Placed] {
        self.own(placed).map_or(&[], |a| a.definition.does.items())
    }

    /// Whether letting `lifted` go at `slot` leaves it where it is.
    pub fn stays_at(&self, surface: Surface, lifted: &Lifted, slot: &Slot) -> bool {
        let Some(row) = lifted.row().filter(|r| r.parent == slot.parent) else { return false };
        let from = self.index_of(surface, row);
        from.is_some_and(|i| slot.index == i || slot.index == i + 1)
    }

    /// Put `lifted` where `landing` says; a group that makes gets the id
    /// `group`.
    pub fn land(&mut self, surface: Surface, lifted: &Lifted, landing: &Landing, group: &str) -> Result<(), Refusal> {
        if let Some(why) = self.why_not_land(surface, lifted, landing) {
            return Err(why);
        }
        match landing {
            Landing::Away => {
                self.lift(surface, lifted);
            }
            Landing::At(slot) => {
                let from = self.lift(surface, lifted);
                let same = lifted.row().is_some_and(|r| r.parent == slot.parent);
                let index = slot.index - usize::from(same && from.is_some_and(|i| i < slot.index));
                let list = self.items_mut(surface, slot.parent.as_deref()).ok_or(Refusal::Gone)?;
                list.insert(index.min(list.len()), lifted.placed().clone());
            }
            Landing::Onto(target) => {
                self.lift(surface, lifted);
                let items = vec![target.clone(), lifted.placed().clone()];
                self.actions.push(new_group(group, self.group_name(&items), items));
                self.replace(surface, &RowAt::top(target.clone()), Placed::Action(group.into()));
            }
        }
        Ok(())
    }

    /// Put `row` in a new group of its own, known by `group`: where it was,
    /// or, for one in a group, just after that.
    pub fn wrap(&mut self, surface: Surface, row: &RowAt, group: &str) -> Result<(), Refusal> {
        let made = Placed::Action(group.into());
        let items = vec![row.placed.clone()];
        let action = new_group(group, self.group_name(&items), items);
        match &row.parent {
            None => self.replace(surface, row, made),
            Some(parent) => {
                let slot = self.after_group(surface, parent)?;
                self.lift(surface, &Lifted::Row(row.clone()));
                self.list_mut(surface).insert(slot.index, made);
            }
        }
        self.actions.push(action);
        Ok(())
    }

    /// An empty group known by `group`, last on `surface`.
    pub fn add_group(&mut self, surface: Surface, group: &str) -> Result<(), Refusal> {
        if self.surfaces.list(surface).len() >= MAX_PLACED {
            return Err(Refusal::Full(surface.label().into()));
        }
        self.actions.push(new_group(group, NEW_GROUP, Vec::new()));
        self.list_mut(surface).push(Placed::Action(group.into()));
        Ok(())
    }

    /// The slot just after the group `parent` on `surface`, if there is room
    /// for one more there.
    pub fn after_group(&self, surface: Surface, parent: &str) -> Result<Slot, Refusal> {
        let list = self.surfaces.list(surface);
        if list.len() >= MAX_PLACED {
            return Err(Refusal::Full(surface.label().into()));
        }
        let at = list.iter().position(|p| *p == Placed::Action(parent.into())).ok_or(Refusal::Gone)?;
        Ok(Slot { parent: None, index: at + 1 })
    }

    /// Put what the group `handle` holds in its place on `surface`. The group
    /// goes once no surface shows it.
    pub fn ungroup(&mut self, surface: Surface, handle: &str) -> Result<(), Refusal> {
        let group = Placed::Action(handle.into());
        let list = self.surfaces.list(surface);
        let at = list.iter().position(|p| *p == group).ok_or(Refusal::Gone)?;
        let loose: Vec<Placed> = self.items_of(&group).iter().filter(|p| !list.contains(p)).cloned().collect();
        if surface.is_row() && loose.iter().any(|p| self.needs_pane(p)) {
            return Err(Refusal::NeedsPane);
        }
        if list.len() - 1 + loose.len() > MAX_PLACED {
            return Err(Refusal::Full(surface.label().into()));
        }
        self.list_mut(surface).splice(at..=at, loose);
        if self.surfaces_of(&group).is_empty() {
            self.forget(handle);
        }
        Ok(())
    }

    /// `placed` goes last on `surface`, or in its group `parent`.
    pub fn append(&mut self, surface: Surface, parent: Option<&str>, placed: Placed) {
        if let Some(list) = self.items_mut(surface, parent) {
            list.push(placed);
        }
    }

    /// `surface` shows its default list.
    pub fn reset(&mut self, surface: Surface) {
        self.surfaces.set(surface, surface.default_list());
    }

    /// The action known by `handle` goes, from every surface and group.
    pub fn forget(&mut self, handle: &str) {
        let gone = Placed::Action(handle.into());
        self.actions.retain(|a| a.handle != handle);
        for action in &mut self.actions {
            if let Does::Group { items, .. } = &mut action.definition.does {
                items.retain(|p| *p != gone);
            }
        }
        for surface in Surface::ALL {
            self.list_mut(surface).retain(|p| *p != gone);
        }
    }

    /// `row`'s place on `surface` shows `placed` instead.
    pub fn replace(&mut self, surface: Surface, row: &RowAt, placed: Placed) {
        let list = self.items_mut(surface, row.parent.as_deref());
        if let Some(entry) = list.and_then(|l| l.iter_mut().find(|p| **p == row.placed)) {
            *entry = placed;
        }
    }

    /// The action known by `old` is known by `new` from now on.
    pub fn rename_handle(&mut self, old: &str, new: &str) {
        for action in self.actions.iter_mut().filter(|a| a.handle == old) {
            action.handle = new.into();
        }
    }

    /// Where `row` is in its list.
    pub fn index_of(&self, surface: Surface, row: &RowAt) -> Option<usize> {
        self.items(surface, row.parent.as_deref()).iter().position(|p| *p == row.placed)
    }

    /// Take `lifted` out of the list it is in: where it was.
    fn lift(&mut self, surface: Surface, lifted: &Lifted) -> Option<usize> {
        let row = lifted.row()?;
        let at = self.index_of(surface, row)?;
        self.items_mut(surface, row.parent.as_deref())?.remove(at);
        Some(at)
    }

    fn items_mut(&mut self, surface: Surface, parent: Option<&str>) -> Option<&mut Vec<Placed>> {
        let Some(parent) = parent else { return Some(self.list_mut(surface)) };
        let group = self.actions.iter_mut().find(|a| a.handle == parent)?;
        match &mut group.definition.does {
            Does::Group { items, .. } => Some(items),
            _ => None,
        }
    }

    fn list_mut(&mut self, surface: Surface) -> &mut Vec<Placed> {
        self.surfaces.list_mut(surface)
    }

    /// What a group of `items` is called until it is named: their kind, when
    /// they are all of one.
    fn group_name(&self, items: &[Placed]) -> &'static str {
        let mut kinds = items.iter().map(|p| self.kind_of(p));
        let Some(first) = kinds.next() else { return NEW_GROUP };
        if kinds.all(|k| k == first) { first.plural() } else { NEW_GROUP }
    }

    /// What kind of action `placed` is.
    pub fn kind_of(&self, placed: &Placed) -> ActionKind {
        match placed {
            Placed::Action(_) => self.own(placed).map_or(ActionKind::Snippet, |a| ActionKind::of(&a.definition.does)),
            Placed::Builtin(_) => ActionKind::Builtin,
            Placed::FavouriteAgent | Placed::Agent(_) => ActionKind::Agent,
            Placed::Panel(_) => ActionKind::Panel,
            Placed::Snippet(_) => ActionKind::Snippet,
            Placed::Extension(_) => ActionKind::Extension,
        }
    }
}

fn new_group(handle: &str, label: &str, items: Vec<Placed>) -> Action {
    let does = Does::Group { items, icon: ChosenIcon::Glyph(Glyph::Star), tint: Tint::Blue };
    Action { handle: handle.into(), definition: Definition { label: label.into(), does, machines: Machines::Every } }
}

#[cfg(test)]
mod tests;
