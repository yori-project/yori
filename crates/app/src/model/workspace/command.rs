//! Running a command: what each one does, and the shared answers commands need
//! (a machine named, the focused folder, the next pane).

use super::super::commands::Command;
use super::super::connect::Asked as RunAsked;
use super::super::jump::Jump;
use super::super::layout::{Axis, PaneId, Rect, TabId, WindowId};
use super::super::machines::MachineId;
use super::super::run::Run;
use super::private::PrivateSlot;
use super::tabs::TabSlot;
use super::{Daemon, Workspace};
use std::path::PathBuf;

impl Workspace {
    /// Run `command`, with `args` where it takes one. A command that can't
    /// run says why and changes nothing (product.md: unknown input never
    /// falls back to "the current thing").
    pub fn run(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        self.version += 1;
        if self.win().prompt.is_some() {
            return Err("answer the question first".into());
        }
        let result = self.command(command, args);
        match &result {
            Ok(()) => self.win_mut().message = None,
            Err(why) => self.win_mut().message = Some(why.clone()),
        }
        self.win_mut().message_about = result.as_ref().err().and_then(|why| self.refusal_about(why));
        result
    }

    /// The machine `why` is about when it says that machine can't be
    /// reached now ("lab isn't answering"): such a refusal goes from the
    /// footer once that machine's state changes, never left
    /// behind.
    pub(super) fn refusal_about(&self, why: &str) -> Option<MachineId> {
        self.machines.list.iter().find(|m| m.reach.refusal(&m.name).as_deref() == Some(why)).map(|m| m.id.clone())
    }

    /// What `command` does (`Workspace::run` says its refusal).
    fn command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::Jump => {
                if self.win_mut().jump.take().is_none() {
                    self.win_mut().person_card = None;
                    self.win_mut().jump = Some(Jump::new(self.jump_items(), &self.recent));
                }
                Ok(())
            }
            Command::Settings => {
                self.open_settings();
                Ok(())
            }
            Command::AgentsView => {
                self.open_agents_view();
                Ok(())
            }
            // The window runs it: it writes `settings.toml`.
            Command::SwitchTheme => Err("switching theme needs the window".into()),
            Command::FavouriteAgent => Err("choosing the favourite agent needs the window".into()),
            Command::NewTab => self.new_tab_in_session(Run::Shell),
            Command::NewSession => self.new_session(Run::Shell),
            // The app's windows.
            Command::NewWindow => self.new_window().map(drop),
            Command::CloseWindow => {
                let window = match args.first() {
                    Some(w) => Some(WindowId::parse(w).ok_or("there's no such window")?),
                    None => None,
                };
                self.close_window(window)
            }
            Command::NextWindow => self.step_window(1).map(drop),
            Command::PreviousWindow => self.step_window(-1).map(drop),
            Command::FocusWindow => match args.first().and_then(|w| WindowId::parse(w)) {
                Some(w) => self.focus_window(w),
                None => Err("go to which window? `window.focus` needs one (`w2`)".into()),
            },
            Command::TabToNewWindow => {
                let tab = match args.first() {
                    Some(t) => Some(TabId::parse(t).ok_or("there's no such tab")?),
                    None => None,
                };
                self.tab_to_new_window(tab).map(drop)
            }
            Command::TabToWindow => {
                let window = args.first().and_then(|w| WindowId::parse(w)).ok_or("move it to which window? (`w2`)")?;
                let tab = match args.get(1) {
                    Some(t) => TabId::parse(t).ok_or("there's no such tab")?,
                    None => self.layout.active().map(|t| t.id).ok_or("there's no tab to move")?,
                };
                self.move_tab_to(tab, window)
            }
            Command::NewTabMenu => self.toggle_new_tab_menu(),
            Command::StartAgent => match args {
                [id] => self.start_agent(id),
                _ => Err("say which agent: agent.start <its catalog id>".into()),
            },
            Command::SelectTab(n) => {
                if self.layout.show_index(usize::from(n.saturating_sub(1))) {
                    self.relayout();
                    self.layout_changed = true;
                    Ok(())
                } else {
                    Err(format!("there's no tab {n}"))
                }
            }
            Command::NextTab | Command::PreviousTab => {
                self.layout.step_tab(if command == Command::NextTab { 1 } else { -1 });
                self.relayout();
                self.layout_changed = true;
                Ok(())
            }
            Command::NextSession | Command::PreviousSession => {
                self.step_group(if command == Command::NextSession { 1 } else { -1 })
            }
            Command::SplitRight => self.split(Axis::Right),
            Command::SplitDown => self.split(Axis::Down),
            Command::EchoSelection => self.echo_selection(),
            Command::NextPane | Command::PreviousPane => {
                self.step_pane(if command == Command::NextPane { 1 } else { -1 })
            }
            Command::ClosePane => match self.layout.focused() {
                Some(pane) => self.close_pane(pane),
                None => Err("there's no pane to close".into()),
            },
            Command::EndTerminal => self.ask_to_end(),
            Command::KeepTerminal => self.toggle_keep(),
            Command::TakeOrHandBack => self.take_or_hand_back(),
            Command::Ask => self.ask_to_drive(),
            Command::HandOver => self.hand_over(args.first().map(String::as_str)),
            Command::NotNow => self.not_now(args.first().map(String::as_str)),
            Command::Share => self.share_focused(),
            Command::SessionHistory => self.history_command(args),
            Command::Chat | Command::ExpandChat | Command::CollapseChat => self.chat_command(command),
            Command::OpenWorktrees | Command::CleanUpWorktree => self.worktrees_command(command, args),
            Command::ToggleSidebar => {
                self.toggle_sidebar();
                Ok(())
            }
            Command::OpenSession => match args {
                [id] => self.open_session(id, None),
                [id, machine, ..] => {
                    let machine = self.machines.find(machine)?.id.clone();
                    self.open_session(id, Some(&machine))
                }
                [] => Err("which session? `session.open` needs its id (and its machine, if not this one)".into()),
            },
            Command::SetSsh => self.set_ssh_command(args),
            Command::StarMachine => {
                let id = self.machine_arg(args, "machine.star")?;
                self.machines.set_star(&id);
                self.layout_changed = true;
                Ok(())
            }
            Command::CollapseMachine => {
                let id = self.machine_arg(args, "machine.collapse")?;
                if !self.machines.collapsed.remove(&id) {
                    self.machines.collapsed.insert(id);
                }
                self.keep_machines();
                self.layout_changed = true;
                Ok(())
            }
            Command::RemoveMachine => {
                let id = self.machine_arg(args, "machine.remove")?;
                self.ask_to_remove(&id)
            }
            Command::RenameMachine => self.rename_command(args),
            Command::UpdateMachine => self.update_command(args, false),
            Command::UpdateAll => self.update_all(),
            Command::MatchMachine => self.update_command(args, true),
            Command::SettingsMachines => {
                self.open_machine_settings();
                Ok(())
            }
            Command::LeaveShared => match args {
                [machine, session, ..] => {
                    let id = self.machines.find(machine)?.id.clone();
                    self.ask_to_leave(&id, session)
                }
                _ => Err("which session? `session.leave` needs its machine and the session's id".into()),
            },
            Command::ConnectMachine => {
                self.open_connect();
                Ok(())
            }
            Command::OpenPairing => {
                let effects = self.connect.open_window()?;
                self.open_connect();
                self.connect_effects(effects);
                Ok(())
            }
            Command::PairNearby => match args.first() {
                Some(who) => {
                    let effects = self.connect.pair(who)?;
                    self.connect_effects(effects);
                    Ok(())
                }
                None => Err("which machine? `connect.pair` needs its name".into()),
            },
            Command::AnswerPairing => {
                let yes = match args.first().map(String::as_str) {
                    Some("yes") => true,
                    Some("no") => false,
                    _ => return Err("what answer? `connect.answer` needs `yes` or `no`".into()),
                };
                let effects = self.connect.answer(yes)?;
                self.connect_effects(effects);
                Ok(())
            }
            Command::LookNearby => {
                let effects = self.connect.look_again()?;
                self.connect_effects(effects);
                Ok(())
            }
            Command::InstallMachine => {
                let [address, rest @ ..] = args else {
                    return Err("where? `connect.install` needs the SSH address (and a name, if you like)".into());
                };
                self.install(address, rest.first().map(String::as_str))
            }
            Command::GoOn | Command::Linger => {
                let asked = if command == Command::GoOn { RunAsked::GoOn } else { RunAsked::Linger };
                let yes = match args.first().map(String::as_str) {
                    Some("yes") => true,
                    Some("no") => false,
                    _ => return Err(format!("what answer? `{}` needs `yes` or `no`", asked.command())),
                };
                self.answer_run(asked, yes)
            }
            Command::AddMachineByKey => {
                let [key, address, rest @ ..] = args else {
                    return Err("which machine? `connect.add-key` needs its key and its address (and a name)".into());
                };
                use super::super::connect::FieldId;
                self.connect.page = super::super::connect::Page::Advanced;
                self.connect.fields.insert(FieldId::Key, key.clone());
                self.connect.fields.insert(FieldId::KeyAddress, address.clone());
                self.connect.fields.insert(FieldId::KeyName, rest.first().cloned().unwrap_or_default());
                let effects = self.connect.add()?;
                self.connect_effects(effects);
                Ok(())
            }
            Command::ToggleFolders
            | Command::ToggleFolder
            | Command::ToggleHidden
            | Command::RefreshFolders
            | Command::OpenFile
            | Command::CopyPath
            | Command::NewTerminalIn
            | Command::Pin
            | Command::Unpin
            | Command::OpenPin
            | Command::GroupPin
            | Command::UngroupPin
            | Command::RenameGroup
            | Command::ViewerFind
            | Command::ViewerFindNext
            | Command::ViewerReload => self.files_command(command, args),
            Command::TerminalFind | Command::TerminalFindNext | Command::TerminalFindPrevious => {
                self.terminal_find_command(command, args)
            }
            Command::ZoomPane => self.toggle_zoom(None),
            // `pane.to-tab [pane] [before tab]`.
            Command::PaneToTab => {
                let pane = match args.first() {
                    Some(p) => PaneId::parse(p).filter(|p| self.panes.contains_key(p)).ok_or("there's no such pane")?,
                    None => self.layout.focused().ok_or("there's no pane to move")?,
                };
                let at = match args.get(1) {
                    Some(t) => TabSlot::Before(TabId::parse(t).ok_or("there's no such tab")?),
                    None => TabSlot::AfterItsTab,
                };
                self.pane_to_tab(pane, at).map(|_| ())
            }
            // `pane.to-private [pane]`: asked of its
            // machine, whose answer (or refusal) comes later.
            Command::PaneToPrivate => {
                let pane = match args.first() {
                    Some(p) => PaneId::parse(p).filter(|p| self.panes.contains_key(p)).ok_or("there's no such pane")?,
                    None => self.layout.focused().ok_or("there's no pane to move")?,
                };
                self.move_to_private(pane, PrivateSlot::AfterItsGroup)
            }
            Command::Git(g) => self.git_command(g, args),
            Command::GitMenu(g) => self.git_menu_command(g, args),
            Command::SelectAll => self.select_all(),
            Command::LineStart => self.send_keys(b"\x01"),
            Command::LineEnd => self.send_keys(b"\x05"),
            Command::DeleteToLineStart => self.send_keys(b"\x15"),
            Command::SendText => match args.join(" ") {
                text if text.is_empty() => Err("send what? `input.send` needs the text".into()),
                text if text.len() > super::super::keymap::MAX_SEND => {
                    Err("that's too much to send as typed: paste it".into())
                }
                text => self.send_keys(text.as_bytes()),
            },
            Command::PreviousPrompt
            | Command::NextPrompt
            | Command::ScrollPageUp
            | Command::ScrollPageDown
            | Command::ScrollLineUp
            | Command::ScrollLineDown
            | Command::ScrollTop
            | Command::ScrollBottom => self.scroll_view(command),
            // The window runs these itself: they need the clipboard.
            Command::Copy | Command::Paste => Err("copy and paste need the window's clipboard".into()),
        }
    }

    /// The machine a command's first argument names.
    fn machine_arg(&self, args: &[String], command: &str) -> Result<MachineId, String> {
        match args.first() {
            Some(who) => Ok(self.machines.find(who)?.id.clone()),
            None => Err(format!("which machine? `{command}` needs its name")),
        }
    }

    /// Why nothing can be started on `machine` now, if it can't.
    pub(super) fn refused_on(&self, machine: &MachineId) -> Option<String> {
        if machine == self.machines.local_id() {
            return (self.daemon != Daemon::Connected).then(|| "not connected to the daemon".to_string());
        }
        match self.machines.get(machine) {
            Some(m) => m.reach.refusal(&m.name),
            None => Some(self.removed(machine).unwrap_or_else(|| "that machine is no longer dialed".into())),
        }
    }

    /// The focused pane's folder: the one its program reported, else the
    /// one the daemon lists; else, on this machine, its home folder.
    pub(super) fn focused_folder(&self) -> Option<PathBuf> {
        let pane = self.layout.focused().and_then(|p| self.panes.get(&p));
        let local = pane.is_none_or(|p| &p.machine == self.machines.local_id());
        let home = if local { self.home.clone() } else { None };
        let Some(pane) = pane else { return home };
        pane.folder.as_ref().map(PathBuf::from).filter(|f| f.is_absolute()).or(home)
    }

    fn step_pane(&mut self, step: isize) -> Result<(), String> {
        let Some(focused) = self.layout.focused() else { return Err("there's no pane to move from".into()) };
        let order = super::super::layout::reading_order(&self.pane_rects_any());
        let Some(i) = order.iter().position(|p| *p == focused) else { return Ok(()) };
        let next = order[(i as isize + step).rem_euclid(order.len() as isize) as usize];
        self.layout.focus(next);
        self.layout_changed = true;
        Ok(())
    }

    /// The tab shown's pane rectangles, in a unit area when nothing's measured yet.
    fn pane_rects_any(&self) -> Vec<(PaneId, Rect)> {
        let Some(tab) = self.layout.active() else { return Vec::new() };
        match self.win().geometry {
            Some(g) => tab.root.rects(g.pane_area, g.gap),
            None => tab.root.rects(Rect::new(0.0, 0.0, 1000.0, 1000.0), 0.0),
        }
    }
}
