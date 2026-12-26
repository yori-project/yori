//! A machine's pins as the sidebar has them: finding one, naming it, its
//! group, and an edit drawn over them before its daemon answers.

use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use std::path::Path;
use yori_client::{Group, GroupId, Pin, PinEdit, PinId, PinItem, Pinned};

/// A pin's name, as its row says it: its folder's last part.
pub fn pin_name(folder: &Path) -> String {
    folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| folder.display().to_string())
}

/// Every pin of `pinned`, with the group it is in (its name), in order.
pub fn all_pins(pinned: &[Pinned]) -> Vec<(&Pin, Option<&Group>)> {
    let mut out = Vec::new();
    for item in pinned {
        match item {
            Pinned::Pin(p) => out.push((p, None)),
            Pinned::Group(g) => out.extend(g.pins.iter().map(|p| (p, Some(g)))),
        }
    }
    out
}

/// The pin of `pinned` that `which` names: its folder's absolute path, its
/// path from `home`, or its name when no other pin has it.
pub fn find_pin<'a>(pinned: &'a [Pinned], which: &str, home: Option<&Path>) -> Result<&'a Pin, Said> {
    let pins = all_pins(pinned);
    let wanted = Path::new(which);
    let full = match home {
        Some(home) if wanted.is_relative() => home.join(wanted),
        _ => wanted.to_path_buf(),
    };
    if let Some((p, _)) = pins.iter().find(|(p, _)| p.folder == full || p.folder == wanted) {
        return Ok(p);
    }
    let named: Vec<&&Pin> = pins.iter().map(|(p, _)| p).filter(|p| pin_name(&p.folder) == which).collect();
    match named.as_slice() {
        [one] => Ok(one),
        [] => Err(refusals::no_pin(Theirs::typed(which)).into()),
        _ => Err(refusals::several_pins(Theirs::typed(which)).into()),
    }
}

/// The group a pin is in.
pub fn group_of(pinned: &[Pinned], pin: PinId) -> Option<&Group> {
    pinned.iter().find_map(|i| match i {
        Pinned::Group(g) if g.pins.iter().any(|p| p.id == pin) => Some(g),
        _ => None,
    })
}

/// Apply `edit` to `pinned` as the daemon would, for drawing it before its
/// answer (a refused one is then undone). A new pin's folder is drawn as
/// given (under `home`, when relative), until the daemon resolves it.
pub fn apply(pinned: &mut Vec<Pinned>, edit: &PinEdit, home: Option<&Path>) {
    match edit {
        PinEdit::Pin { pin, folder, before } => {
            let folder = match home {
                Some(h) if folder.is_relative() => h.join(folder),
                _ => folder.clone(),
            };
            let at = top_index(pinned, *before);
            pinned.insert(at, Pinned::Pin(Pin { id: *pin, folder }));
        }
        PinEdit::Unpin(PinItem::Pin(pin)) => {
            take(pinned, *pin);
        }
        PinEdit::Unpin(PinItem::Group(group)) => pinned.retain(|i| id_of(i) != PinItem::Group(*group)),
        PinEdit::Group { pin, onto, group } => group_onto(pinned, *pin, *onto, *group),
        PinEdit::Ungroup { pin, before } => {
            if let Some(p) = take(pinned, *pin) {
                let at = top_index(pinned, *before);
                pinned.insert(at, Pinned::Pin(p));
            }
        }
        PinEdit::Rename { group, name } => rename(pinned, *group, name),
        PinEdit::Move { item, before } => move_item(pinned, *item, *before),
    }
}

/// What names a pin or a group among the pins.
fn id_of(i: &Pinned) -> PinItem {
    match i {
        Pinned::Pin(p) => PinItem::Pin(p.id),
        Pinned::Group(g) => PinItem::Group(g.id),
    }
}

/// Where among the top-level items one goes before `before`: at the end
/// when there is none, or it isn't there.
fn top_index(pinned: &[Pinned], before: Option<PinItem>) -> usize {
    before.and_then(|b| pinned.iter().position(|i| id_of(i) == b)).unwrap_or(pinned.len())
}

/// Take a pin out of wherever it is, undoing a group left with one.
fn take(pinned: &mut Vec<Pinned>, pin: PinId) -> Option<Pin> {
    for i in 0..pinned.len() {
        match &mut pinned[i] {
            Pinned::Pin(p) if p.id == pin => {
                let Pinned::Pin(p) = pinned.remove(i) else { unreachable!() };
                return Some(p);
            }
            Pinned::Group(g) => {
                if let Some(j) = g.pins.iter().position(|p| p.id == pin) {
                    let p = g.pins.remove(j);
                    if g.pins.len() == 1 {
                        let last = g.pins.remove(0);
                        pinned[i] = Pinned::Pin(last);
                    }
                    return Some(p);
                }
            }
            _ => {}
        }
    }
    None
}

/// Drop `pin` onto `onto`: onto a group, or a pin in one, it joins that
/// group; onto a pin alone, the two become group `group`.
fn group_onto(pinned: &mut Vec<Pinned>, pin: PinId, onto: PinItem, group: GroupId) {
    if onto == PinItem::Pin(pin) {
        return;
    }
    let Some(moved) = take(pinned, pin) else { return };
    // Onto a group, or a pin in one: it joins that group.
    let target = pinned.iter().position(|i| match (i, onto) {
        (Pinned::Group(g), PinItem::Group(id)) => g.id == id,
        (Pinned::Group(g), PinItem::Pin(p)) => g.pins.iter().any(|x| x.id == p),
        (Pinned::Pin(x), PinItem::Pin(p)) => x.id == p,
        _ => false,
    });
    match target.map(|i| &mut pinned[i]) {
        Some(Pinned::Group(g)) => g.pins.push(moved),
        Some(slot @ Pinned::Pin(_)) => {
            let Pinned::Pin(first) = slot.clone() else { unreachable!() };
            *slot = Pinned::Group(Group { id: group, name: "Group".into(), pins: vec![first, moved] });
        }
        None => pinned.push(Pinned::Pin(moved)),
    }
}

/// Name group `group` `name`.
fn rename(pinned: &mut [Pinned], group: GroupId, name: &str) {
    for i in pinned.iter_mut() {
        if let Pinned::Group(g) = i
            && g.id == group
        {
            g.name = name.to_string();
        }
    }
}

/// Move `item` before `before` among the top-level items, or a pin within
/// its own group, as its daemon moves it.
fn move_item(pinned: &mut Vec<Pinned>, item: PinItem, before: Option<PinItem>) {
    if let Some(i) = pinned.iter().position(|x| id_of(x) == item) {
        let moved = pinned.remove(i);
        let at = top_index(pinned, before);
        pinned.insert(at, moved);
    } else if let PinItem::Pin(pin) = item {
        // A pin moves within its own group too, as
        // its daemon moves it.
        for g in pinned.iter_mut().filter_map(|i| match i {
            Pinned::Group(g) => Some(g),
            _ => None,
        }) {
            if let Some(i) = g.pins.iter().position(|p| p.id == pin) {
                let moved = g.pins.remove(i);
                let at = match before {
                    Some(PinItem::Pin(b)) => g.pins.iter().position(|p| p.id == b).unwrap_or(g.pins.len()),
                    _ => g.pins.len(),
                };
                g.pins.insert(at, moved);
                break;
            }
        }
    }
}

/// Whether `folder` (a terminal's folder, as listed) is `pin` or under it:
/// what a pin's row counts.
pub fn inside(folder: &Path, pin: &Path) -> bool {
    folder.starts_with(pin)
}
