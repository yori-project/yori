//! A change to the quick actions, made as an edit of the file's own text:
//! only what the change is about is written, at the parser's own positions.
//! The result is read again, and refused unless it says exactly what was
//! meant.

use super::parse::{Parsed, parse_to_edit};
use super::{
    Action, Change, Definition, Does, FILE, MAX_ACTIONS, MAX_PLACED, Membership, Placed, Surface, edit_entry, edit_list,
};
use crate::model::toml_text::BY_HAND;

/// `text` with `change` made, an entry that needs an id given `id`; an error
/// says why nothing was changed.
pub fn apply(text: &str, change: &Change, id: &str) -> Result<String, String> {
    let mut edit = Edit { text: text.to_string(), meant: parse_to_edit(text)? };
    match change {
        Change::Save { from, to, lists } => edit.save(from.as_ref(), to, lists, id)?,
        Change::Delete(action) => edit.delete(action)?,
        Change::Arrange { surface, before, after } => edit.arrange(*surface, before, after.clone())?,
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
    fn save(&mut self, from: Option<&Action>, to: &Definition, lists: &[Membership], id: &str) -> Result<(), String> {
        let handle = match from {
            Some(from) => {
                let i = self.find(from)?;
                let at = &self.meant.places[i];
                let handle = if at.known_by_id { from.handle.clone() } else { id.to_string() };
                self.text = edit_entry::edited(&self.text, at, &from.definition, to, &handle);
                self.meant.actions[i] = Action { handle: handle.clone(), definition: to.clone() };
                handle
            }
            None => {
                if self.meant.entries >= MAX_ACTIONS {
                    return Err(format!("there can be {MAX_ACTIONS} quick actions: delete one first"));
                }
                self.text.push_str(&edit_entry::new_entry(&self.text, to, id));
                self.meant.actions.push(Action { handle: id.to_string(), definition: to.clone() });
                id.to_string()
            }
        };
        let placed = Placed::Action(handle);
        for Membership { surface, before, member } in lists {
            let mut after = before.clone();
            after.retain(|p| *member || *p != placed);
            if *member && !after.contains(&placed) {
                after.push(placed.clone());
            }
            self.arrange(*surface, before, after)?;
        }
        Ok(())
    }

    fn delete(&mut self, action: &Action) -> Result<(), String> {
        let i = self.find(action)?;
        self.text = edit_entry::without(&self.text, &self.meant, &self.meant.places[i])?;
        self.meant.actions.remove(i);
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
        let affected: Vec<(String, Definition)> = self
            .meant
            .actions
            .iter()
            .filter_map(|a| match &a.definition.does {
                Does::Group { items, .. } if items.contains(placed) => Some((a.handle.clone(), a.definition.clone())),
                _ => None,
            })
            .collect();
        for (handle, from) in affected {
            let fresh = parse_to_edit(&self.text)?;
            let Some(i) = fresh.actions.iter().position(|a| a.handle == handle) else { continue };
            let mut to = from.clone();
            if let Does::Group { items, .. } = &mut to.does {
                items.retain(|p| p != placed);
            }
            self.text = edit_entry::edited(&self.text, &fresh.places[i], &from, &to, &handle);
            if let Some(slot) = self.meant.actions.iter_mut().find(|a| a.handle == handle) {
                slot.definition = to;
            }
        }
        Ok(())
    }

    fn arrange(&mut self, surface: Surface, before: &[Placed], after: Vec<Placed>) -> Result<(), String> {
        self.check_seen(surface, before)?;
        if after.len() > MAX_PLACED {
            return Err(format!("a place can have {MAX_PLACED} quick actions: take one off it first"));
        }
        if before != after {
            self.text = edit_list::arranged(&self.text, surface, before, &after)?;
            self.meant.surfaces.set(surface, after);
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
        if said {
            Ok(self.text)
        } else {
            Err(format!("{FILE} is written in a way this can't be changed in: {BY_HAND}"))
        }
    }
}
