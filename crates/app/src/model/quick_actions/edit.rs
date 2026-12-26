//! A change to the quick actions, made as an edit of the file's own text:
//! only what the change is about is written, at the parser's own positions.
//! The result is read again, and refused unless it says exactly what was
//! meant.

use super::parse::{Parsed, parse_to_edit};
use super::{
    Action, Change, ChosenIcon, Definition, Does, FILE, Glyph, MAX_ACTIONS, MAX_PLACED, Machines, Membership, Placed,
    Surface, Tint, edit_entry, edit_list,
};
use crate::model::entry_id::handle_of;
use crate::model::toml_text::BY_HAND;

/// `text` with `change` made, an entry that needs an id given `id`; an error
/// says why nothing was changed.
pub fn apply(text: &str, change: &Change, id: &str) -> Result<String, String> {
    let mut edit = Edit { text: text.to_string(), meant: parse_to_edit(text)?, id_seq: 0 };
    edit.apply_change(change, id)?;
    edit.checked()
}

/// A drag-and-drop grouping request on one surface.
struct GroupDrop<'a> {
    surface: Surface,
    before: &'a [Placed],
    target: &'a Placed,
    dragged: &'a Placed,
    new_label: &'a str,
    id: &'a str,
}

/// A change being made.
struct Edit {
    /// The text so far.
    text: String,
    /// What the file is to say: its problems and places are those of the
    /// text it started from.
    meant: Parsed,
    /// Counter for assigning distinct derived ids when multiple un-id'd
    /// actions receive ids in one atomic edit.
    id_seq: u32,
}

impl Edit {
    fn apply_change(&mut self, change: &Change, id: &str) -> Result<(), String> {
        match change {
            Change::Save { from, to, lists } => self.save(from.as_ref(), to, lists, id),
            Change::Delete(action) => self.delete(action),
            Change::Arrange { surface, before, after } => self.arrange(*surface, before, after.clone(), id),
            Change::Reset { surface, before } => self.reset(*surface, before),
            Change::GroupOnSurface { surface, before, target, dragged, new_label } => {
                self.group_on_surface(GroupDrop { surface: *surface, before, target, dragged, new_label, id })
            }
            Change::Ungroup { surface, before, group } => self.ungroup(*surface, before, group, id),
        }
    }

    fn save(&mut self, from: Option<&Action>, to: &Definition, lists: &[Membership], id: &str) -> Result<(), String> {
        let mut to = to.clone();
        if let Does::Group { items, .. } = &mut to.does {
            self.resolve_unidd_items(items, id)?;
        }
        let handle = match from {
            Some(from) => self.save_existing(from, &to, id)?,
            None => self.save_new(&to, id)?,
        };
        self.apply_memberships(&Placed::Action(handle), lists, id)
    }

    fn apply_memberships(&mut self, placed: &Placed, lists: &[Membership], id: &str) -> Result<(), String> {
        for Membership { surface, before, member } in lists {
            let mut after = before.clone();
            after.retain(|p| *member || p != placed);
            if *member && !after.contains(placed) {
                after.push(placed.clone());
            }
            self.arrange(*surface, before, after, id)?;
        }
        Ok(())
    }

    fn save_existing(&mut self, from: &Action, to: &Definition, id: &str) -> Result<String, String> {
        let i = self.find(from)?;
        let fresh = parse_to_edit(&self.text)?;
        let at = &fresh.places[i];
        let table_index = at.table_index;
        let handle = if at.known_by_id { from.handle.clone() } else { self.next_id(id) };
        self.text = edit_entry::edited(&self.text, at, &from.definition, to, &handle);
        if let (Does::Group { items: before, .. }, Does::Group { items: after, .. }) = (&from.definition.does, &to.does)
            && before != after
        {
            self.text = edit_list::arrange_items(&self.text, table_index, before, after)?;
        }
        self.meant.actions[i] = Action { handle: handle.clone(), definition: to.clone() };
        Ok(handle)
    }

    fn save_new(&mut self, to: &Definition, id: &str) -> Result<String, String> {
        if self.meant.entries >= MAX_ACTIONS {
            return Err(format!("there can be {MAX_ACTIONS} quick actions: delete one first"));
        }
        let handle = self.next_id(id);
        self.text.push_str(&edit_entry::new_entry(&self.text, to, &handle));
        self.meant.actions.push(Action { handle: handle.clone(), definition: to.clone() });
        Ok(handle)
    }

    fn delete(&mut self, action: &Action) -> Result<(), String> {
        let i = self.find(action)?;
        let deleted_table = self.meant.places[i].table_index;
        self.text = edit_entry::without(&self.text, &self.meant, &self.meant.places[i])?;
        self.meant.actions.remove(i);
        self.meant.places.remove(i);
        for place in &mut self.meant.places {
            if place.table_index > deleted_table {
                place.table_index -= 1;
            }
        }
        let placed = Placed::Action(action.handle.clone());
        for surface in Surface::ALL {
            self.text = edit_list::without(&self.text, surface, &placed)?;
            let mut list = self.meant.surfaces.list(surface).to_vec();
            list.retain(|p| *p != placed);
            self.meant.surfaces.set(surface, list);
        }
        self.remove_from_groups(&placed)?;
        Ok(())
    }

    fn remove_from_groups(&mut self, placed: &Placed) -> Result<(), String> {
        let indices: Vec<usize> = self
            .meant
            .actions
            .iter()
            .enumerate()
            .filter_map(|(i, a)| match &a.definition.does {
                Does::Group { items, .. } if items.contains(placed) => Some(i),
                _ => None,
            })
            .collect();
        for i in indices {
            let table_index = self.meant.places[i].table_index;
            self.text = edit_list::remove_from_items(&self.text, table_index, placed)?;
            let action = &mut self.meant.actions[i];
            if let Does::Group { items, .. } = &mut action.definition.does {
                items.retain(|p| p != placed);
            }
            if !self.meant.places[i].known_by_id {
                action.handle = handle_of(&action.definition);
            }
        }
        Ok(())
    }

    fn arrange(&mut self, surface: Surface, before: &[Placed], mut after: Vec<Placed>, id: &str) -> Result<(), String> {
        self.check_seen(surface, before)?;
        if after.len() > MAX_PLACED {
            return Err(format!("a place can have {MAX_PLACED} quick actions: take one off it first"));
        }
        self.resolve_unidd_items(&mut after, id)?;
        if before != after {
            self.text = edit_list::arranged(&self.text, surface, before, &after)?;
            self.meant.surfaces.set(surface, after);
        }
        Ok(())
    }

    fn group_on_surface(&mut self, drop: GroupDrop<'_>) -> Result<(), String> {
        self.check_seen(drop.surface, drop.before)?;
        if drop.target == drop.dragged {
            return Ok(());
        }
        if self.is_group_placed(drop.dragged) {
            return Err("groups can't contain other groups".into());
        }
        if let Placed::Action(group_id) = drop.target
            && let Some(group) = self.meant.actions.iter().find(|a| a.handle == *group_id).cloned()
            && group.definition.does.is_group()
        {
            return self.add_into_existing_group(&drop, &group);
        }
        self.create_group_from_pair(&drop)
    }

    fn add_into_existing_group(&mut self, drop: &GroupDrop<'_>, group: &Action) -> Result<(), String> {
        let mut to = group.definition.clone();
        if let Does::Group { items, .. } = &mut to.does
            && !items.contains(drop.dragged)
        {
            if items.len() >= MAX_PLACED {
                return Err(format!("a group can have {MAX_PLACED} quick actions: remove one first"));
            }
            items.push(drop.dragged.clone());
            self.resolve_unidd_items(items, drop.id)?;
            self.save_existing(group, &to, drop.id)?;
        }
        let after: Vec<Placed> = drop.before.iter().filter(|p| *p != drop.dragged).cloned().collect();
        self.arrange(drop.surface, drop.before, after, drop.id)
    }

    fn create_group_from_pair(&mut self, drop: &GroupDrop<'_>) -> Result<(), String> {
        let mut items = vec![drop.target.clone(), drop.dragged.clone()];
        self.resolve_unidd_items(&mut items, drop.id)?;
        let def = Definition {
            label: drop.new_label.to_string(),
            does: Does::Group { items, icon: ChosenIcon::Glyph(Glyph::Star), tint: Tint::Blue },
            machines: Machines::Every,
        };
        let handle = self.save_new(&def, drop.id)?;
        let mut after = Vec::with_capacity(drop.before.len());
        for entry in drop.before {
            if entry == drop.dragged {
                continue;
            }
            if entry == drop.target {
                after.push(Placed::Action(handle.clone()));
            } else {
                after.push(entry.clone());
            }
        }
        self.arrange(drop.surface, drop.before, after, drop.id)
    }

    fn ungroup(&mut self, surface: Surface, before: &[Placed], group: &Action, id: &str) -> Result<(), String> {
        self.check_seen(surface, before)?;
        let Does::Group { items, .. } = &group.definition.does else {
            return Err("only a group can be ungrouped".into());
        };
        let placed = Placed::Action(group.handle.clone());
        let after = self.unpack_group_list(surface, before, &placed, items);
        self.arrange(surface, before, after, id)?;
        let used_elsewhere =
            Surface::ALL.into_iter().any(|s| s != surface && self.meant.surfaces.list(s).contains(&placed));
        if !used_elsewhere {
            self.delete(group)?;
        }
        Ok(())
    }

    fn unpack_group_list(&self, surface: Surface, before: &[Placed], placed: &Placed, items: &[Placed]) -> Vec<Placed> {
        let mut after = Vec::new();
        for entry in before {
            if entry == placed {
                self.push_unpacked(surface, before, items, &mut after);
            } else if !after.contains(entry) && after.len() < MAX_PLACED {
                after.push(entry.clone());
            }
        }
        after
    }

    fn push_unpacked(&self, surface: Surface, before: &[Placed], items: &[Placed], after: &mut Vec<Placed>) {
        for member in items {
            let incompatible = surface.is_row() && self.placed_needs_pane(member);
            if !incompatible && !after.contains(member) && !before.contains(member) && after.len() < MAX_PLACED {
                after.push(member.clone());
            }
        }
    }

    fn is_group_placed(&self, placed: &Placed) -> bool {
        let Placed::Action(id) = placed else { return false };
        self.meant.actions.iter().any(|a| a.handle == *id && a.definition.does.is_group())
    }

    fn placed_needs_pane(&self, placed: &Placed) -> bool {
        match placed {
            Placed::Action(id) => self.meant.actions.iter().any(|a| a.handle == *id && a.definition.does.needs_pane()),
            Placed::Builtin(b) => Does::Builtin(*b).needs_pane(),
            Placed::Panel(p) => Does::Panel(*p).needs_pane(),
            _ => false,
        }
    }

    /// Assign real ids in `actions.toml` to any hand-written `~...` action
    /// handles being placed onto a surface or into a group (M4).
    fn resolve_unidd_items(&mut self, items: &mut [Placed], base_id: &str) -> Result<(), String> {
        for item in items.iter_mut() {
            let Placed::Action(handle) = item else { continue };
            if !handle.starts_with('~') {
                continue;
            }
            let Some(i) = self.meant.actions.iter().position(|a| a.handle == *handle) else { continue };
            let fresh = parse_to_edit(&self.text)?;
            let Some(place) = fresh.places.get(i) else { continue };
            let assigned = self.next_id(base_id);
            self.text = edit_entry::assign_id(&self.text, place, &assigned);
            self.meant.actions[i].handle = assigned.clone();
            self.meant.places[i].known_by_id = true;
            *handle = assigned;
        }
        Ok(())
    }

    fn next_id(&mut self, base: &str) -> String {
        let seq = self.id_seq;
        self.id_seq += 1;
        if seq == 0 {
            return base.to_string();
        }
        format!("{base}_{seq}")
    }

    fn reset(&mut self, surface: Surface, before: &[Placed]) -> Result<(), String> {
        self.check_seen(surface, before)?;
        self.text = edit_list::removed(&self.text, surface)?;
        self.meant.surfaces.set(surface, surface.default_list());
        Ok(())
    }

    /// Where `from` is now, if the file still says it as the person saw it.
    fn find(&self, from: &Action) -> Result<usize, String> {
        let label = &from.definition.label;
        let mut known = self.meant.actions.iter().enumerate().filter(|(_, a)| a.handle == from.handle);
        let (i, now) = known.next().ok_or_else(|| format!("`{label}` was changed or deleted in {FILE} meanwhile"))?;
        if known.next().is_some() {
            return Err(format!("{FILE} has `{label}` twice, with nothing to tell them apart: {BY_HAND}"));
        }
        if now != from {
            return Err(format!("`{label}` was changed in {FILE} meanwhile"));
        }
        Ok(i)
    }

    /// Refuse a change to the list of `surface` where it isn't as the person
    /// saw it.
    fn check_seen(&self, surface: Surface, seen: &[Placed]) -> Result<(), String> {
        if self.meant.surfaces.list(surface) != seen {
            return Err(format!("the list `{}` was changed in {FILE} meanwhile", surface.key()));
        }
        Ok(())
    }

    /// The text, if it says what was meant.
    fn checked(self) -> Result<String, String> {
        let said = parse_to_edit(&self.text).is_ok_and(|read| {
            // An action or an entry over the most there can be is read once
            // there is room, after those meant.
            read.actions.starts_with(&self.meant.actions)
                && read.surfaces.show_detected_agents == self.meant.surfaces.show_detected_agents
                && Surface::ALL.iter().all(|s| read.surfaces.list(*s).starts_with(self.meant.surfaces.list(*s)))
        });
        if said {
            Ok(self.text)
        } else {
            Err(format!("{FILE} is written in a way this can't be changed in: {BY_HAND}"))
        }
    }
}
