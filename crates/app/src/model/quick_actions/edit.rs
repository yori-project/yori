//! A change to the quick actions, made as an edit of the file's own text:
//! only what the change is about is written, at the parser's own positions.
//! The result is read again, and refused unless it says exactly what was
//! meant.

use super::parse::{EntryAt, Parsed, parse_to_edit};
use super::{
    Action, Change, Definition, Does, Edited, FILE, MAX_ACTIONS, MAX_PLACED, Placed, QuickActions, Surface, edit_entry,
    edit_list,
};
use crate::model::entry_id::handle_of;
use crate::model::toml_text::BY_HAND;

/// `text` with `change` made; an error says why nothing was changed.
pub fn apply(text: &str, change: &Change) -> Result<String, String> {
    let mut edit = Edit { text: text.to_string(), meant: parse_to_edit(text)? };
    match change {
        Change::Edit(edited) => edit.edit(edited)?,
        Change::Reset { surface, before } => edit.reset(*surface, before)?,
    }
    edit.checked()
}

/// A change being made.
struct Edit {
    /// The text so far.
    text: String,
    /// What the file is to say: its problems and places are those of the
    /// text it started from.
    meant: Parsed,
}

impl Edit {
    /// Ids first and new actions next, so what names them can; what is gone
    /// last, once nothing names it.
    fn edit(&mut self, edited: &Edited) -> Result<(), String> {
        let mut from = edited.from.clone();
        for (handle, id) in &edited.named {
            self.name(from.find(handle), id)?;
            from.rename_handle(handle, id);
        }
        let to = &edited.to;
        for made in to.actions.iter().filter(|a| from.find(&a.handle).is_none()) {
            self.add(made)?;
        }
        for was in &from.actions {
            if let Some(now) = to.find(&was.handle).filter(|now| *now != was) {
                self.save(was, &now.definition)?;
            }
        }
        self.arrange_and_delete(&from, to)
    }

    fn arrange_and_delete(&mut self, from: &QuickActions, to: &QuickActions) -> Result<(), String> {
        for surface in Surface::ALL {
            self.arrange(surface, from.surfaces.list(surface), to.surfaces.list(surface))?;
        }
        for gone in from.actions.iter().filter(|a| to.find(&a.handle).is_none()) {
            self.delete(gone)?;
        }
        Ok(())
    }

    /// Give the hand-written action `action` the id `id` in the file.
    fn name(&mut self, action: Option<&Action>, id: &str) -> Result<(), String> {
        let Some(action) = action else { return Ok(()) };
        let i = self.find(action)?;
        self.text = edit_entry::assign_id(&self.text, &self.place(i)?, id);
        self.meant.actions[i].handle = id.to_string();
        Ok(())
    }

    /// Where the action `i` of those meant is in the text so far.
    fn place(&self, i: usize) -> Result<EntryAt, String> {
        let mut now = parse_to_edit(&self.text)?;
        if i < now.places.len() { Ok(now.places.swap_remove(i)) } else { Err(cannot_be_changed()) }
    }

    fn add(&mut self, made: &Action) -> Result<(), String> {
        if self.meant.entries >= MAX_ACTIONS {
            return Err(format!("there can be {MAX_ACTIONS} quick actions: delete one first"));
        }
        self.text.push_str(&edit_entry::new_entry(&self.text, &made.definition, &made.handle));
        self.meant.entries += 1;
        self.meant.actions.push(made.clone());
        Ok(())
    }

    fn save(&mut self, was: &Action, to: &Definition) -> Result<(), String> {
        let i = self.find(was)?;
        let at = self.place(i)?;
        self.text = edit_entry::edited(&self.text, &at, &was.definition, to);
        let (before, after) = (was.definition.does.items(), to.does.items());
        if was.definition.does.is_group() && to.does.is_group() && before != after {
            self.text = edit_list::arrange_items(&self.text, at.table_index, before, after)?;
        }
        self.meant.actions[i].definition = to.clone();
        Ok(())
    }

    fn arrange(&mut self, surface: Surface, before: &[Placed], after: &[Placed]) -> Result<(), String> {
        if before == after {
            return Ok(());
        }
        self.check_seen(surface, before)?;
        if after.len() > MAX_PLACED {
            return Err(format!("a place can have {MAX_PLACED} quick actions: take one off it first"));
        }
        self.text = edit_list::arranged(&self.text, surface, before, after)?;
        self.meant.surfaces.set(surface, after.to_vec());
        Ok(())
    }

    /// Take `action` out of the file, and out of every list the person hadn't
    /// seen it in.
    fn delete(&mut self, action: &Action) -> Result<(), String> {
        let i = self.find(action)?;
        let now = parse_to_edit(&self.text)?;
        let at = now.places.get(i).ok_or_else(cannot_be_changed)?;
        self.text = edit_entry::without(&self.text, &now, at)?;
        self.meant.entries -= 1;
        self.meant.actions.remove(i);
        let placed = Placed::Action(action.handle.clone());
        for surface in Surface::ALL {
            self.text = edit_list::without(&self.text, surface, &placed)?;
            let mut list = self.meant.surfaces.list(surface).to_vec();
            list.retain(|p| *p != placed);
            self.meant.surfaces.set(surface, list);
        }
        self.remove_from_groups(&placed)
    }

    fn remove_from_groups(&mut self, placed: &Placed) -> Result<(), String> {
        for i in 0..self.meant.actions.len() {
            if !self.meant.actions[i].definition.does.items().contains(placed) {
                continue;
            }
            let at = self.place(i)?;
            self.text = edit_list::remove_from_items(&self.text, at.table_index, placed)?;
            let action = &mut self.meant.actions[i];
            if let Does::Group { items, .. } = &mut action.definition.does {
                items.retain(|p| p != placed);
            }
            if !at.known_by_id {
                action.handle = handle_of(&action.definition);
            }
        }
        Ok(())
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
        if said { Ok(self.text) } else { Err(cannot_be_changed()) }
    }
}

fn cannot_be_changed() -> String {
    format!("{FILE} is written in a way this can't be changed in: {BY_HAND}")
}
