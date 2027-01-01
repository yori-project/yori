//! Pins and their groups: each machine's pins as drawn, the edits asked
//! of its daemon, the quick actions on a pin or a group, and which terminals
//! and sessions sit in a pinned folder.

use super::super::super::files::{self as f};
use super::super::super::machines::{MachineId, Place};
use super::super::super::run::Run;
use super::super::Workspace;
use super::super::effect::Effect;
use super::tree_path;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use std::path::{Path, PathBuf};
use yori_client::{GroupId, PinEdit, PinId, PinItem, Pinned, SessionId};

/// The most characters in a group's name.
const MAX_GROUP_NAME: usize = 64;

impl Workspace {
    /// `machine`'s pins as drawn (its daemon's, this app's edits over them).
    pub fn shown_pins(&self, machine: &MachineId) -> Vec<Pinned> {
        let kept = self.machines.get(machine).and_then(|m| m.pins.as_ref());
        let home = self.full_path(machine, "");
        self.files.shown_pins(machine, kept, home.is_absolute().then_some(home.as_path()))
    }

    /// The pin of `machine` that `which` names (its folder's path, from
    /// home or absolute, or its name when no other pin has it).
    pub(super) fn pin_named(&self, machine: &MachineId, which: &str) -> Result<yori_client::Pin, Said> {
        let full = self.full_path(machine, &tree_path(which));
        if full.is_absolute()
            && let Some(pin) = self.pin_of_folder(machine, &full)
        {
            return Ok(pin);
        }
        let shown = self.shown_pins(machine);
        let home = self.full_path(machine, "");
        let home = home.is_absolute().then_some(home);
        Ok(f::find_pin(&shown, &tree_path(which), home.as_deref())?.clone())
    }

    /// Edit `machine`'s pins: drawn at once, sent to its daemon, undone
    /// with its reason if refused. Never queued while it isn't
    /// answering.
    pub(in super::super) fn edit_pins(&mut self, machine: &MachineId, edit: PinEdit) -> Result<(), Said> {
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        if let Some(why) = self.machines.get(machine).and_then(|m| m.pins.as_ref()).and_then(|p| p.read_only.clone()) {
            return Err(Said::AsSent(why));
        }
        let op = self.files.push_edit(machine, edit.clone());
        self.effects.push(Effect::EditPins { machine: machine.clone(), op, edit });
        self.close_unpinned(machine);
        Ok(())
    }

    /// An edit to a machine's pins was answered.
    pub fn on_pins_edited(&mut self, op: u64, result: Result<(), Said>) {
        let machine = self.files.answered(op);
        if let Some(m) = &machine {
            self.close_unpinned(m);
        }
        if let (Err(why), Some(m)) = (result, machine) {
            let name = self.machines.get(&m).map(|m| m.name.clone()).unwrap_or_default();
            self.say(refusals::pins(Theirs::name(name), why));
        }
    }

    /// Pin `folder` (from home, or absolute) of `machine`, at the end, and
    /// show its folders so the new pin is in view.
    pub(in super::super) fn pin(&mut self, machine: &MachineId, folder: &str) -> Result<(), Said> {
        if folder.is_empty() {
            return Err(refusals::usage(Theirs::code("pin.add <machine> <folder>")).into());
        }
        let full = self.full_path(machine, folder);
        if self.pin_of_folder(machine, &full).is_some() {
            return Err(refusals::pinned_already(Theirs::name(f::pin_name(&full))).into());
        }
        // Absolute once its daemon has said where its home is (a listing:
        // this app's own `HOME` may not be its daemon's); until then the
        // folder as typed, which that daemon resolves, and which no quick
        // action opens until it has kept it ([`Workspace::pin_folder`]).
        let listed = self.files.trees.get(machine).and_then(|t| t.home.clone());
        let folder = match listed {
            Some(home) if Path::new(folder).is_relative() => home.join(folder),
            _ => PathBuf::from(folder),
        };
        self.edit_pins(machine, PinEdit::Pin { pin: PinId::fresh(), folder, before: None })?;
        self.machines.collapsed.remove(machine);
        Ok(())
    }

    /// Drop `pin` onto `onto`: a group of the two, or it joins onto's group.
    pub fn drop_pin(&mut self, machine: &MachineId, pin: PinId, onto: PinItem) -> Result<(), Said> {
        if onto == PinItem::Pin(pin) {
            return Ok(());
        }
        let shown = self.shown_pins(machine);
        // Onto a pin of its own group: nothing changes.
        let same = f::group_of(&shown, pin).is_some_and(|g| match onto {
            PinItem::Group(id) => g.id == id,
            PinItem::Pin(p) => g.pins.iter().any(|x| x.id == p),
        });
        if same {
            return Ok(());
        }
        self.edit_pins(machine, PinEdit::Group { pin, onto, group: GroupId::fresh() })
    }

    /// Let go of `item` (a pin or a group) between rows:
    /// before `before` (`None`: at the end), at the top or in `group`.
    /// Within where it is, it moves; a grouped pin let go at the top leaves
    /// its group there; a pin let go in another group joins it (at its
    /// end); a group goes only among the top level.
    pub fn place_pin(
        &mut self,
        machine: &MachineId,
        item: PinItem,
        before: Option<PinItem>,
        group: Option<GroupId>,
    ) -> Result<(), Said> {
        if before == Some(item) {
            return Ok(());
        }
        let shown = self.shown_pins(machine);
        let from = match item {
            PinItem::Pin(p) => f::group_of(&shown, p).map(|g| g.id),
            PinItem::Group(_) => None,
        };
        match (item, group) {
            (PinItem::Group(_), Some(_)) => Ok(()),
            (PinItem::Group(_), None) => self.edit_pins(machine, PinEdit::Move { item, before }),
            (PinItem::Pin(_), g) if from == g => self.edit_pins(machine, PinEdit::Move { item, before }),
            (PinItem::Pin(pin), None) => self.edit_pins(machine, PinEdit::Ungroup { pin, before }),
            (PinItem::Pin(pin), Some(g)) => self.drop_pin(machine, pin, PinItem::Group(g)),
        }
    }

    /// Drag `pin` out of its group, to the end.
    pub fn ungroup(&mut self, machine: &MachineId, pin: PinId) -> Result<(), Said> {
        let shown = self.shown_pins(machine);
        if f::group_of(&shown, pin).is_none() {
            return Err(refusals::not_in_group().into());
        }
        self.edit_pins(machine, PinEdit::Ungroup { pin, before: None })
    }

    /// Rename `group` (at most [`MAX_GROUP_NAME`] characters, none of them a control
    /// character; the daemon checks too).
    pub fn rename_group(&mut self, machine: &MachineId, group: GroupId, name: &str) -> Result<(), Said> {
        let name = name.trim();
        if name.is_empty() {
            return Err(refusals::group_needs_name().into());
        }
        if name.chars().count() > MAX_GROUP_NAME {
            return Err(refusals::group_name_long(Theirs::number(MAX_GROUP_NAME)).into());
        }
        if name.chars().any(char::is_control) {
            return Err(refusals::group_name_control().into());
        }
        self.edit_pins(machine, PinEdit::Rename { group, name: name.to_string() })
    }

    /// Expand or collapse a group in the sidebar (clicking it).
    pub fn toggle_group(&mut self, machine: &MachineId, group: GroupId) {
        let key = (machine.clone(), group);
        if !self.files.collapsed.remove(&key) {
            self.files.collapsed.insert(key);
        }
        self.layout_changed = true;
    }

    /// A pin's first quick action: a new terminal tab in its folder. A
    /// missing one says so.
    pub fn open_pin(&mut self, machine: &MachineId, pin: PinId) -> Result<(), Said> {
        let folder = self.pin_folder(machine, pin)?;
        self.new_terminal_in(machine, &folder)
    }

    /// A pin's folder, absolute, or why there's none to use: unpinned,
    /// missing, or still being pinned (the folder as typed, until its
    /// machine's daemon has kept it), so no quick action starts anything
    /// in a folder relative to wherever that daemon runs.
    pub fn pin_folder(&self, machine: &MachineId, pin: PinId) -> Result<PathBuf, Said> {
        let folder = self.kept_pin_folder(machine, pin)?;
        if self.files.missing.contains(&(machine.clone(), folder.clone())) {
            return Err(refusals::folder_missing(Theirs::path(folder.display().to_string())).into());
        }
        Ok(folder)
    }

    /// A pin's folder, absolute, once its machine's daemon has kept it, or
    /// why there's none: unpinned, or still being pinned.
    pub(crate) fn kept_pin_folder(&self, machine: &MachineId, pin: PinId) -> Result<PathBuf, Said> {
        let shown = self.shown_pins(machine);
        let Some((p, _)) = f::all_pins(&shown).into_iter().find(|(p, _)| p.id == pin) else {
            return Err(refusals::unpinned().into());
        };
        let folder = p.folder.clone();
        // Sent as typed and not kept yet: where it is is its daemon's to say.
        let as_typed = self.files.pending.iter().any(|p| {
            &p.machine == machine
                && matches!(&p.edit, PinEdit::Pin { pin: id, folder, .. } if *id == pin && folder.is_relative())
        });
        if folder.is_relative() || as_typed {
            return Err(refusals::being_pinned(Theirs::name(f::pin_name(&folder))).into());
        }
        Ok(folder)
    }

    /// A group's quick action: a terminal tab in each of its pins, at most 8.
    pub fn open_group(&mut self, machine: &MachineId, group: GroupId) -> Result<(), Said> {
        let shown = self.shown_pins(machine);
        let pins: Vec<PinId> = shown
            .iter()
            .find_map(|i| match i {
                Pinned::Group(g) if g.id == group => Some(g.pins.iter().map(|p| p.id).take(8).collect()),
                _ => None,
            })
            .ok_or_else(refusals::group_undone)?;
        for pin in pins {
            self.open_pin(machine, pin)?;
        }
        Ok(())
    }

    /// The pin each of `machine`'s terminals shows under:
    /// the deepest pin whose folder its folder is or is inside,
    /// compared resolved as [`Workspace::tabs_in`] does. A terminal in no
    /// pin's folder isn't in the map: it stays in its machine's list.
    pub fn terminal_pins(&self, machine: &MachineId) -> std::collections::HashMap<yori_client::TerminalId, PinId> {
        let mut out = std::collections::HashMap::new();
        let Some(m) = self.machines.get(machine).filter(|m| !m.is_shared()) else { return out };
        let shown = self.shown_pins(machine);
        if shown.is_empty() {
            return out;
        }
        let aliases = self.aliases(machine);
        // Only a pin its daemon has kept (absolute) holds anything.
        let pins: Vec<(PinId, PathBuf)> = f::all_pins(&shown)
            .into_iter()
            .filter(|(p, _)| p.folder.is_absolute())
            .map(|(p, _)| (p.id, f::resolve(&p.folder, &aliases)))
            .collect();
        for t in m.sessions.iter().flat_map(|s| &s.terminals) {
            let Some(folder) = &t.folder else { continue };
            let folder = f::resolve(folder, &aliases);
            let deepest =
                pins.iter().filter(|(_, pf)| f::inside(&folder, pf)).max_by_key(|(_, pf)| pf.components().count());
            if let Some((pin, _)) = deepest {
                out.insert(t.id.clone(), *pin);
            }
        }
        out
    }

    /// Which pins each of `machine`'s sessions has a terminal under
    /// ([`Workspace::terminal_pins`]), each pin once, in the pins' order:
    /// `state`'s `sidebar.sessions[].pins`.
    pub fn session_pins(&self, machine: &MachineId) -> std::collections::HashMap<yori_client::SessionId, Vec<PinId>> {
        let by_terminal = self.terminal_pins(machine);
        let order: Vec<PinId> = f::all_pins(&self.shown_pins(machine)).into_iter().map(|(p, _)| p.id).collect();
        let mut out = std::collections::HashMap::new();
        let Some(m) = self.machines.get(machine) else { return out };
        for s in &m.sessions {
            let mut pins: Vec<PinId> = s.terminals.iter().filter_map(|t| by_terminal.get(&t.id).copied()).collect();
            pins.sort_by_key(|p| order.iter().position(|o| o == p));
            pins.dedup();
            if !pins.is_empty() {
                out.insert(s.id.clone(), pins);
            }
        }
        out
    }

    /// How many tabs open here have a pane on `machine` whose folder is
    /// `folder` or inside it (a pin's count).
    /// Compared resolved ([`f::resolve`]): a terminal's folder is as its
    /// shell reached it, a pin as its daemon resolved it.
    pub fn tabs_in(&self, machine: &MachineId, folder: &Path) -> usize {
        let aliases = self.aliases(machine);
        let folder = f::resolve(folder, &aliases);
        self.layout
            .tabs()
            .iter()
            .filter(|t| {
                t.root.panes().iter().any(|id| {
                    self.panes.get(id).is_some_and(|p| {
                        &p.machine == machine
                            && p.folder
                                .as_deref()
                                .is_some_and(|f| f::inside(&f::resolve(Path::new(f), &aliases), &folder))
                    })
                })
            })
            .count()
    }

    /// What's known of `machine`'s symlinks: the folders listed whose
    /// path crosses one, and for this machine its home as given (`HOME`)
    /// and as its daemon resolved it.
    pub(super) fn aliases(&self, machine: &MachineId) -> Vec<(PathBuf, PathBuf)> {
        let tree = self.files.trees.get(machine);
        let mut aliases = tree.map(|t| t.aliases()).unwrap_or_default();
        if machine == self.machines.local_id()
            && let (Some(given), Some(resolved)) = (&self.home, tree.and_then(|t| t.home.as_ref()))
            && given != resolved
        {
            aliases.push((given.clone(), resolved.clone()));
        }
        aliases
    }

    /// The pin of `folder` (absolute) on `machine`, if one is: compared
    /// resolved, so a folder reached through a symlink is pinned too.
    pub fn pin_of_folder(&self, machine: &MachineId, folder: &Path) -> Option<yori_client::Pin> {
        let aliases = self.aliases(machine);
        let folder = f::resolve(folder, &aliases);
        let shown = self.shown_pins(machine);
        f::all_pins(&shown).into_iter().map(|(p, _)| p).find(|p| f::resolve(&p.folder, &aliases) == folder).cloned()
    }

    /// A machine row's +: a new session with the user's shell in that
    /// machine's home, in a tab of its own.
    pub fn new_terminal_on(&mut self, machine: &MachineId) -> Result<(), Said> {
        self.new_session_on(machine.clone(), Run::Shell).map(drop)
    }

    /// A new terminal tab in `folder` of `machine`: in the session
    /// there named after the folder, the most recently used if several,
    /// else in a new session started there.
    pub fn new_terminal_in(&mut self, machine: &MachineId, folder: &Path) -> Result<(), Said> {
        self.new_tab_running_in(machine, folder, Run::Shell)
    }

    /// A new tab in `folder` of `machine`, in the session
    /// [`Workspace::new_terminal_in`] picks, running `run` (a pin's agent).
    /// Resolve the existing session that `new_tab_running_in` would reuse for `folder` on `machine`.
    pub(in super::super) fn folder_session(&self, machine: &MachineId, folder: &Path) -> Option<SessionId> {
        let m = self.machine_view(machine)?;
        let ids = match folder.file_name().and_then(|n| n.to_str()) {
            Some(name) => m.sessions_by_name.get(name)?,
            None => m.sessions_by_name.get(&f::pin_name(folder))?,
        };
        if ids.len() == 1 {
            return Some(ids[0].clone());
        }
        self.recent_places
            .iter()
            .find(|p| &p.machine == machine && ids.contains(&p.session))
            .map(|p| p.session.clone())
            .or_else(|| ids.first().cloned())
    }

    pub(in super::super) fn new_tab_running_in(
        &mut self,
        machine: &MachineId,
        folder: &Path,
        run: Run,
    ) -> Result<(), Said> {
        match self.folder_session(machine, folder) {
            Some(session) => {
                self.new_tab_in(Place::new(machine.clone(), session), Some(folder.to_path_buf()), run).map(drop)
            }
            None => self.new_session_in(machine.clone(), Some(folder.to_path_buf()), run).map(drop),
        }
    }

    /// Remember the session of the pane focused now, most recent first.
    pub(in super::super) fn note_used(&mut self) {
        let Some(place) = self.layout.stored_focus().and_then(|p| self.place_of_pane(p).cloned()) else { return };
        if self.recent_places.first() == Some(&place) {
            return;
        }
        self.recent_places.retain(|p| *p != place);
        self.recent_places.insert(0, place);
        self.recent_places.truncate(64);
    }
}
