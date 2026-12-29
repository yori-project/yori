//! Jump anywhere: what it lists and in which order, searching again when the
//! list changes, and going to what was picked.

use super::super::commands::Command;
use super::super::jump::{self, Forwarding, Item, Target};
use super::super::layout::WindowId;
use super::super::machines::{MachineId, MachineView, SessionView};
use super::Workspace;
use crate::language::messages::jump as says;
use crate::language::messages::layouts;
use crate::language::messages::words::joined;
use crate::language::{Message, Said, Theirs};
use crate::model::layout_card::Asked;
use crate::model::layouts::YORI;
use crate::model::sidebar;

impl Workspace {
    /// What Jump anywhere lists, in its own order: each machine's sessions
    /// as the sidebar lists them, those shared with you included (with
    /// their terminals, where a session has several), every machine (what
    /// the rail shows), every pin of the machines this home owns, each
    /// other machine's SSH address and forwards, the open tabs, the snippets,
    /// the installed extensions, every command that runs alone, with its key,
    /// the themes and the layouts.
    /// At most [`jump::MAX_CANDIDATES`] sessions, terminals and pins.
    pub fn jump_items(&self) -> Vec<Item> {
        let mut items = self.session_items();
        let room = jump::MAX_CANDIDATES.saturating_sub(items.len());
        items.extend(self.machine_items());
        items.extend(self.pin_items(room));
        items.extend(self.ssh_items());
        items.extend(self.forward_items());
        items.extend(self.tab_items());
        items.extend(self.to_window_items());
        items.extend(self.hand_over_items());
        items.extend(self.snippet_items());
        items.extend(self.quick_action_items());
        items.extend(self.extension_items());
        items.extend(self.command_items());
        items.extend(self.theme_items());
        items.extend(self.layout_items());
        items.extend(self.block_items());
        items
    }

    /// Each machine's sessions, and a session's terminals where it has
    /// several: at most [`jump::MAX_CANDIDATES`] of them.
    fn session_items(&self) -> Vec<Item> {
        let local = self.machines.local_id();
        let mut items = Vec::new();
        for m in self.machines.owned().chain(self.machines.shared()) {
            let on = (&m.id != local).then(|| Theirs::name(&m.name));
            for s in &m.sessions {
                if items.len() >= jump::MAX_CANDIDATES {
                    return items;
                }
                items.push(session_item(m, s, on.clone()));
                let terminals = if s.terminals.len() > 1 { s.terminals.as_slice() } else { &[] };
                let room = jump::MAX_CANDIDATES - items.len();
                items.extend(terminals.iter().take(room).map(|t| terminal_item(m, s, t, on.clone())));
            }
        }
        items
    }

    /// Every machine (what the rail shows): "This machine" found by either
    /// name.
    fn machine_items(&self) -> Vec<Item> {
        let local = self.machines.local_id();
        let now = std::time::SystemTime::now();
        let detail = |m: &MachineView| match &m.id == local {
            true => joined(says::machine(), joined(Theirs::name(&m.name), m.words(now))),
            false => joined(says::machine(), m.words(now)),
        };
        let item = |m: &MachineView| Item {
            target: Target::Machine(m.id.as_str().into()),
            title: m.label(),
            detail: Some(detail(m).into()),
            key: None,
            runs: None,
        };
        self.machines.visible_owned().chain(self.machines.shared()).map(item).collect()
    }

    /// Every pin of every machine this home owns, as drawn, at most `room`
    /// of them: "ci · build", "pin · ~/code/ci" (its folder from home, or
    /// absolute outside it).
    fn pin_items(&self, room: usize) -> Vec<Item> {
        let mut items = Vec::new();
        for m in self.machines.owned() {
            let shown = self.shown_pins(&m.id);
            for (p, _) in super::super::files::all_pins(&shown) {
                if items.len() >= room {
                    return items;
                }
                let folder = p.folder.display().to_string();
                items.push(Item {
                    target: Target::Pin { machine: m.id.as_str().into(), pin: p.id },
                    title: joined(Theirs::name(super::super::files::pin_name(&p.folder)), Theirs::name(&m.name)).into(),
                    detail: Some(joined(says::pin(), Theirs::path(self.short_folder(&m.id, &folder))).into()),
                    key: None,
                    runs: None,
                });
            }
        }
        items
    }

    /// Each other machine's SSH address card (`machine.set-ssh`).
    fn ssh_items(&self) -> Vec<Item> {
        let local = self.machines.local_id();
        let item = |m: &MachineView| Item {
            target: Target::SshAddress(m.id.as_str().into()),
            title: says::ssh_address(Theirs::name(&m.name)).into(),
            detail: Some(match &m.ssh {
                Some(ssh) => joined(says::machine(), says::ssh(Theirs::address(ssh))).into(),
                None => joined(says::machine(), says::no_ssh()).into(),
            }),
            key: None,
            runs: None,
        };
        self.machines.owned().filter(|m| &m.id != local).map(item).collect()
    }

    /// Forwarding a port of each other machine this home owns, and
    /// stopping each forward this device's daemon holds.
    fn forward_items(&self) -> Vec<Item> {
        let local = self.machines.local_id();
        let item = |target: Forwarding, title: Message| Item {
            target: Target::Forward(target),
            title: title.into(),
            detail: Some(says::forward().into()),
            key: None,
            runs: None,
        };
        let open = self.machines.owned().filter(|m| &m.id != local).map(|m| {
            item(Forwarding::Open { machine: m.id.as_str().into() }, says::forward_port(Theirs::name(&m.name)))
        });
        let stop = self.machines.forwards.list().iter().map(|f| {
            let id = MachineId::of(&f.fingerprint);
            let name = self.machines.get(&id).map_or(f.machine.as_str(), |m| m.name.as_str());
            item(
                Forwarding::Stop { machine: id.as_str().into(), port: f.port },
                says::stop_forwarding(Theirs::name(name), Theirs::number(f.port)),
            )
        });
        open.chain(stop).collect()
    }

    /// Every open tab, in every window: a tab on another machine saying
    /// where, one in another window saying so; numbered within its window,
    /// as ⌘1–9 there.
    fn tab_items(&self) -> Vec<Item> {
        let here = self.layout.current();
        let mut items = Vec::new();
        for window in self.layout.windows() {
            for (i, tab) in self.layout.tabs_in(*window).iter().enumerate() {
                let number = Theirs::number(i + 1);
                let mut detail = match self.place_of_tab(tab.id).map(|p| self.label(p)) {
                    Some(label) => joined(says::tab(number), label),
                    None => says::tab(number),
                };
                if *window != here {
                    detail = joined(detail, says::other_window());
                }
                items.push(Item {
                    target: Target::Tab(tab.id),
                    title: self.tab_title(tab.id),
                    detail: Some(detail.into()),
                    key: None,
                    runs: None,
                });
            }
        }
        items
    }

    /// The tab shown to another window: one row per other window, named by
    /// the tab it shows.
    fn to_window_items(&self) -> Vec<Item> {
        if self.layout.active().is_none() {
            return Vec::new();
        }
        let here = self.layout.current();
        let item = |window: &WindowId| Item {
            target: Target::ToWindow(window.to_string()),
            title: self
                .layout
                .active_in(*window)
                .map_or_else(|| says::other_window().into(), |t| says::move_tab_to(self.tab_title(t.id)).into()),
            detail: Some(Theirs::id(window.to_string()).into()),
            key: None,
            runs: None,
        };
        self.layout.windows().iter().filter(|w| **w != here).map(item).collect()
    }

    /// Handing the focused pane over to anyone who watches it and may
    /// drive, while it drives.
    fn hand_over_items(&self) -> Vec<Item> {
        let Some(p) = self.keyboard_pane().and_then(|p| self.panes.get(&p)).filter(|p| p.is_driving()) else {
            return Vec::new();
        };
        let item = |m: yori_client::Member| {
            let named_alike = p.presence.watchers.iter().filter(|o| o.name == m.name).count() > 1;
            let who = match m.fingerprint {
                Some(f) if named_alike => format!("{} {}", m.name, f.short()),
                _ => m.name.clone(),
            };
            Item {
                target: Target::HandOver(who.clone()),
                title: says::hand_over(Theirs::name(who)).into(),
                detail: Some(Theirs::id(Command::HandOver.id()).into()),
                key: None,
                runs: None,
            }
        };
        self.may_be_handed(p).into_iter().map(item).collect()
    }

    /// Every installed extension, by its name.
    fn extension_items(&self) -> Vec<Item> {
        let item = |e: &crate::panel::Extension| Item {
            target: Target::Extension(e.repository.clone()),
            title: Theirs::name(&e.name).into(),
            detail: Some(says::extension().into()),
            key: None,
            runs: None,
        };
        self.extensions.iter().map(item).collect()
    }

    /// Every command that runs alone, with its key; the session history
    /// only where this home is an Owner of the focused session's machine (a
    /// member's history isn't theirs to read).
    fn command_items(&self) -> Vec<Item> {
        let listed = |c: &Command| {
            !c.needs_argument() && *c != Command::Jump && (*c != Command::SessionHistory || self.history_offered())
        };
        let item = |command: Command| Item {
            target: Target::Command(command),
            title: self.command_title(command),
            detail: None,
            key: self.keymap.label(command),
            runs: None,
        };
        Command::all().into_iter().filter(listed).map(item).collect()
    }

    /// The themes, and following the system.
    fn theme_items(&self) -> Vec<Item> {
        let item = |id: &str, title: Message| Item {
            target: Target::Theme(id.into()),
            title: title.into(),
            detail: Some(says::theme().into()),
            key: None,
            runs: None,
        };
        let mut items: Vec<Item> =
            self.themes.iter().map(|(id, name)| item(id, says::theme_named(Theirs::name(name)))).collect();
        items.push(item("system", says::system_theme()));
        items
    }

    /// The layouts, Yori's own first.
    fn layout_items(&self) -> Vec<Item> {
        let item = |name: &str| Item {
            target: Target::Layout(name.into()),
            title: match name {
                YORI => layouts::yoris().into(),
                name => layouts::layout_named(Theirs::name(name)).into(),
            },
            detail: Some(layouts::layout().into()),
            key: None,
            runs: None,
        };
        self.layout_names().map(item).collect()
    }

    /// Each node offers the action that would change its visibility,
    /// including those under a hidden parent.
    fn block_items(&self) -> Vec<Item> {
        self.tree()
            .walk()
            .map(|node| {
                let id = node.id.as_str();
                let name = Theirs::name(id);
                let (target, title) = if self.win().change_of(node).is_hidden(node) {
                    (Target::ShowBlock(id.into()), layouts::show_named(name))
                } else {
                    (Target::HideBlock(id.into()), layouts::hide_named(name))
                };
                Item { target, title: title.into(), detail: Some(layouts::layout().into()), key: None, runs: None }
            })
            .collect()
    }

    /// The list changed under an open Jump anywhere: search it again.
    pub fn refresh_jump(&mut self) {
        // Each window's Jump anywhere, listed as from that window ("other
        // window" for the rest), whichever window is acted in.
        let here = self.layout.current();
        let open: Vec<super::super::layout::WindowId> =
            self.windows().filter(|(_, v)| v.jump.is_some()).map(|(w, _)| w).collect();
        for window in open {
            self.layout.set_current(window);
            let naming = self.win().jump.as_ref().and_then(|jump| jump.naming);
            let items = naming.map_or_else(|| self.jump_items(), |copying| vec![Item::naming(copying)]);
            let (recent, languages) = (self.recent.clone(), self.languages.clone());
            if let Some(j) = self.win_mut().jump.as_mut() {
                j.set_items(items, &recent, &languages);
            }
        }
        self.layout.set_current(here);
    }

    /// Remember that `target` was picked (Jump anywhere ranks it first).
    pub fn used(&mut self, target: Target) {
        self.recent.retain(|t| *t != target);
        self.recent.insert(0, target);
        self.recent.truncate(jump::RECENT_KEPT);
    }

    /// Go to the pane showing `terminal`, or open its session and go
    /// to the pane it got.
    pub fn open_terminal(&mut self, machine: &str, session: &str, terminal: &str) -> Result<(), Said> {
        self.place_for(Asked::terminal())?;
        let machine = MachineId::new(machine);
        let shows = |w: &Workspace| {
            w.panes
                .values()
                .find(|p| p.machine == machine && p.terminal.as_ref().is_some_and(|t| t.as_str() == terminal))
                .map(|p| p.id)
        };
        if shows(self).is_none() {
            self.open_session(session, Some(&machine))?;
        }
        if shows(self).is_none() {
            self.open_terminal_tab(&machine, session, terminal)?;
        }
        match shows(self) {
            Some(pane) => {
                self.layout.focus(pane);
                self.relayout();
                self.layout_changed = true;
                Ok(())
            }
            None => Err(says::no_such_terminal(Theirs::id(terminal)).into()),
        }
    }
}

/// A session's row, on its machine (`on`, none for this one).
fn session_item(m: &MachineView, s: &SessionView, on: Option<Theirs>) -> Item {
    let state = sidebar::state_words(&sidebar::session_state(&s.terminals));
    let session = match on {
        Some(machine) => joined(says::session(), machine),
        None => says::session(),
    };
    let detail = match state {
        Some(state) => joined(session, state),
        None => session,
    };
    Item {
        target: Target::Session { machine: m.id.as_str().into(), session: s.id.as_str().into() },
        title: Theirs::name(&s.name).into(),
        detail: Some(detail.into()),
        key: None,
        runs: None,
    }
}

/// A terminal's row, in its session on its machine (`on`).
fn terminal_item(m: &MachineView, s: &SessionView, t: &yori_client::Terminal, on: Option<Theirs>) -> Item {
    let session = Theirs::name(&s.name);
    Item {
        target: Target::Terminal {
            machine: m.id.as_str().into(),
            session: s.id.as_str().into(),
            terminal: t.id.as_str().into(),
        },
        title: Theirs::name(&t.name).into(),
        detail: Some(match on {
            Some(machine) => joined(says::in_session(session), machine).into(),
            None => says::in_session(session).into(),
        }),
        key: None,
        runs: None,
    }
}
