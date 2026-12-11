//! Jump anywhere: what it lists and in which order, searching again when the
//! list changes, and going to what was picked.

use super::super::commands::Command;
use super::super::jump::{self, Item, Target};
use super::super::machines::MachineId;
use super::Workspace;

impl Workspace {
    /// What Jump anywhere lists, in its own order: each machine's sessions
    /// as the sidebar lists them, those shared with you included (with
    /// their terminals, where a session has several), every machine (what
    /// the rail shows), every pin of the machines this home owns, the open
    /// tabs, every command that runs alone, with its key, and the themes.
    /// At most [`jump::MAX_CANDIDATES`] sessions, terminals and pins.
    pub fn jump_items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        let listed = self.session_items(&mut items);
        self.machine_items(&mut items);
        self.pin_items(&mut items, jump::MAX_CANDIDATES - listed);
        self.tab_items(&mut items);
        self.hand_over_items(&mut items);
        self.command_items(&mut items);
        self.theme_items(&mut items);
        items
    }

    /// Each machine's sessions, and the terminals of a session of several,
    /// at most [`jump::MAX_CANDIDATES`] in all: how many it listed.
    fn session_items(&self, items: &mut Vec<Item>) -> usize {
        let local = self.machines.local_id().clone();
        let mut sessions = 0;
        let order = self.machines.owned().chain(self.machines.shared());
        'machines: for m in order {
            let on = if m.id == local { String::new() } else { format!(" · {}", m.name) };
            for s in &m.sessions {
                let state = super::super::state::session_state(&s.terminals);
                let detail =
                    if state == "running" { format!("session{on}") } else { format!("session{on} · {state}") };
                if sessions >= jump::MAX_CANDIDATES {
                    break 'machines;
                }
                sessions += 1;
                items.push(Item {
                    target: Target::Session { machine: m.id.as_str().into(), session: s.id.as_str().into() },
                    title: s.name.clone(),
                    detail,
                    key: None,
                });
                if s.terminals.len() < 2 {
                    continue;
                }
                for t in &s.terminals {
                    if sessions >= jump::MAX_CANDIDATES {
                        break 'machines;
                    }
                    sessions += 1;
                    items.push(Item {
                        target: Target::Terminal {
                            machine: m.id.as_str().into(),
                            session: s.id.as_str().into(),
                            terminal: t.id.as_str().into(),
                        },
                        title: t.name.clone(),
                        detail: format!("in {}{on}", s.name),
                        key: None,
                    });
                }
            }
        }
        sessions
    }

    /// Every machine (what the rail shows), and each other machine's SSH
    /// address card (`machine.set-ssh`).
    fn machine_items(&self, items: &mut Vec<Item>) {
        let local = self.machines.local_id().clone();
        for m in &self.machines.list {
            let now = std::time::SystemTime::now();
            items.push(Item {
                target: Target::Machine(m.id.as_str().into()),
                // "This machine" found by either name.
                title: m.label().to_string(),
                detail: if m.id == local {
                    format!("machine · {} · {}", m.name, m.words(now))
                } else {
                    format!("machine · {}", m.words(now))
                },
                key: None,
            });
        }
        for m in self.machines.owned().filter(|m| m.id != local) {
            let detail = match &m.ssh {
                Some(ssh) => format!("machine · ssh {ssh}"),
                None => "machine · no SSH address".into(),
            };
            items.push(Item {
                target: Target::SshAddress(m.id.as_str().into()),
                title: format!("SSH address for {}…", m.name),
                detail,
                key: None,
            });
        }
    }

    /// Every pin of every machine this home owns, as drawn, at most `room`
    /// of them: "ci · build", "pin · ~/code/ci" (its folder from home, or
    /// absolute outside it).
    fn pin_items(&self, items: &mut Vec<Item>, room: usize) {
        let mut room = room;
        for m in self.machines.owned() {
            let shown = self.shown_pins(&m.id);
            for (p, _) in super::super::files::all_pins(&shown) {
                if room == 0 {
                    return;
                }
                room -= 1;
                let folder = p.folder.display().to_string();
                items.push(Item {
                    target: Target::Pin { machine: m.id.as_str().into(), pin: p.id },
                    title: format!("{} · {}", super::super::files::pin_name(&p.folder), m.name),
                    detail: format!("pin · {}", self.short_folder(&m.id, &folder)),
                    key: None,
                });
            }
        }
    }

    /// Every open tab, in every window: a tab on another machine saying
    /// where, one in another window saying so; numbered within its window,
    /// as ⌘1–9 there. Then the tab shown moved to another window: one row
    /// per other window, named by the tab it shows.
    fn tab_items(&self, items: &mut Vec<Item>) {
        let here = self.layout.current();
        for window in self.layout.windows() {
            for (i, tab) in self.layout.tabs_in(*window).iter().enumerate() {
                let mut detail = match self.place_of_tab(tab.id).map(|p| self.label(p)) {
                    Some(label) if !label.is_empty() => format!("tab {} · {label}", i + 1),
                    _ => format!("tab {}", i + 1),
                };
                if *window != here {
                    detail.push_str(" · other window");
                }
                items.push(Item { target: Target::Tab(tab.id), title: self.tab_title(tab.id), detail, key: None });
            }
        }
        if self.layout.active().is_none() {
            return;
        }
        for window in self.layout.windows().iter().filter(|w| **w != here) {
            let shows = self.layout.active_in(*window).map(|t| self.tab_title(t.id)).unwrap_or_default();
            items.push(Item {
                target: Target::ToWindow(window.to_string()),
                title: format!("Move tab to window: {shows}"),
                detail: window.to_string(),
                key: None,
            });
        }
    }

    /// Handing the focused pane over to anyone who watches it and may
    /// drive, while it drives.
    fn hand_over_items(&self, items: &mut Vec<Item>) {
        let Some(p) = self.layout.focused().and_then(|p| self.panes.get(&p)).filter(|p| p.is_driving()) else {
            return;
        };
        for m in self.may_be_handed(p) {
            let who = match m.fingerprint {
                Some(f) if p.presence.watchers.iter().filter(|o| o.name == m.name).count() > 1 => {
                    format!("{} {}", m.name, f.short())
                }
                _ => m.name.clone(),
            };
            items.push(Item {
                target: Target::HandOver(who.clone()),
                title: format!("Hand over to {who}"),
                detail: "drive.hand-over".into(),
                key: None,
            });
        }
    }

    /// Every command that runs alone, with its key.
    fn command_items(&self, items: &mut Vec<Item>) {
        for command in Command::all() {
            if command.needs_argument() || command == Command::Jump {
                continue;
            }
            // Only where this home is an Owner of the focused session's
            // machine: a member's history isn't theirs to read.
            if command == Command::SessionHistory && !self.history_offered() {
                continue;
            }
            items.push(Item {
                target: Target::Command(command),
                title: self.command_title(command),
                detail: String::new(),
                key: self.keymap.label(command),
            });
        }
    }

    /// The themes, and following the system's.
    fn theme_items(&self, items: &mut Vec<Item>) {
        for (id, name) in &self.themes {
            items.push(Item {
                target: Target::Theme(id.clone()),
                title: format!("Theme: {name}"),
                detail: "theme".into(),
                key: None,
            });
        }
        items.push(Item {
            target: Target::Theme("system".into()),
            title: "Theme: follow the system".into(),
            detail: "theme".into(),
            key: None,
        });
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
            let items = self.jump_items();
            let recent = self.recent.clone();
            if let Some(j) = self.win_mut().jump.as_mut() {
                j.set_items(items, &recent);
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
    pub fn open_terminal(&mut self, machine: &str, session: &str, terminal: &str) -> Result<(), String> {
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
            None => Err(format!("no terminal called `{terminal}` is running")),
        }
    }
}
