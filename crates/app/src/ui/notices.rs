//! What the client heard: a turn of its notices, each pane's queue a
//! bounded part, applied to the model; and whether a newer build has been
//! installed. Its own module as the client thread's way back in.

use super::App;
use super::frame_pacing::ECHO;
use crate::bridge::{Area, Notice};
use crate::model::layout::{PaneId, WindowId};
use crate::model::machines::MachineId;
use std::time::SystemTime;

impl App {
    /// A turn of what the client heard (each pane's queue a bounded part).
    pub(super) fn take_notices(&mut self) {
        for notice in self.bridge.notices() {
            let why = notice.kind();
            self.noting(why, |app| app.notice(notice));
        }
    }

    /// Whether a newer build has been installed over the one running: the
    /// footer then says to quit and reopen. One `stat`, made when a
    /// newer build may have come: a session list, a pane's redraw (every
    /// reattach after the daemon restarts) and the window gaining focus;
    /// never on a timer.
    pub(super) fn check_build(&mut self) {
        if !self.workspace.new_build && self.exe.as_ref().is_some_and(|e| e.replaced()) {
            self.workspace.new_build = true;
            self.redraw_all();
        }
    }

    fn notice(&mut self, notice: Notice) {
        // Nothing the person did: what it says goes to the window in front
        // (a refusal in the window it ran in, the rest there).
        let front = self.workspace.front_window();
        self.enter_window(front);
        let redraw = match notice.area() {
            Area::ThisMachine => self.this_machine_notice(notice),
            Area::Machines => self.machines_notice(notice),
            Area::MachineAnswers => self.machine_answer(notice),
            Area::SessionAnswers => self.session_answer(notice),
            Area::Panes => self.pane_notice(notice),
            Area::Dialogs => self.dialog_notice(notice),
        };
        // A machine's, a session's or an agent's change shows in every
        // window's sidebar.
        if redraw == Redraw::All {
            self.redraw_all();
        }
    }

    fn this_machine_notice(&mut self, notice: Notice) -> Redraw {
        match notice {
            Notice::Connected { this } => self.daemon_connected(this),
            Notice::Unavailable(why) => self.workspace.on_unavailable(why),
            Notice::Sessions(list) => {
                self.workspace.on_sessions(list);
                self.check_build();
            }
            Notice::LatestRelease(latest) => self.workspace.on_latest_release(latest),
            Notice::ThisRelay(relay) => self.workspace.machines.this_relay = relay,
            Notice::DirectPaths(direct_paths) => self.workspace.machines.direct_paths = direct_paths,
            Notice::Forwards(notice) => self.workspace.on_forwards(notice),
            Notice::NotOpened(why) => self.workspace.say(why),
            // The bridge keeps a pane's queue itself.
            Notice::Queue { .. } => {}
            _ => unreachable!("only this machine's notices reach `this_machine_notice`"),
        }
        Redraw::All
    }

    /// This machine's daemon answered: who this machine is, if it said,
    /// before anything is opened.
    fn daemon_connected(&mut self, this: Option<(MachineId, String)>) {
        if let Some((id, name)) = this {
            self.workspace.on_this_machine(id, name);
        }
        self.workspace.on_connected();
    }

    fn machines_notice(&mut self, notice: Notice) -> Redraw {
        match notice {
            Notice::Machines(list) => self.workspace.on_machines(list),
            Notice::Reach { machine, reach } => {
                return Redraw::all_if(self.workspace.on_machine_reach(&machine, reach));
            }
            Notice::MachineConnected { machine, rtt } => {
                self.workspace.on_machine_connected(&machine);
                if let Some(m) = self.workspace.machines.get_mut(&machine) {
                    m.live_rtt = Some(rtt);
                }
            }
            Notice::Build { machine, build } => self.workspace.on_build(&machine, build, SystemTime::now()),
            Notice::FilesNotRead { machine, told } => {
                self.workspace.on_files_not_read(&machine, told, SystemTime::now())
            }
            Notice::MachineSessions { machine, sessions } => self.workspace.on_machine_sessions(&machine, sessions),
            Notice::Pins { machine, pins } => self.workspace.on_machine_pins(&machine, pins),
            _ => unreachable!("only the machines' notices reach `machines_notice`"),
        }
        Redraw::All
    }

    fn machine_answer(&mut self, notice: Notice) -> Redraw {
        match notice {
            Notice::Named { machine, name, result } => self.workspace.on_named(&machine, &name, result),
            Notice::SshSet { machine, ssh, result } => self.workspace.on_ssh_set(&machine, ssh, result),
            Notice::Updated { machine, result } => self.workspace.on_updated(&machine, result),
            Notice::RelaySet { machine, on, result } => self.workspace.on_relay_set(&machine, on, result),
            Notice::NotForgotten { machine, why } => self.workspace.on_not_forgotten(&machine, why),
            Notice::Looked { machine, result } => return Redraw::all_if(self.workspace.on_looked(&machine, result)),
            Notice::GitChecked { machine, result } => self.workspace.on_git_checked(&machine, result),
            _ => unreachable!("only answers about a machine reach `machine_answer`"),
        }
        Redraw::All
    }

    fn session_answer(&mut self, notice: Notice) -> Redraw {
        match notice {
            Notice::Ended(result) => self.workspace.on_ended(result),
            Notice::Kept(keep, result) => self.workspace.on_kept(keep, result),
            Notice::Arranged { op, result } => self.workspace.on_arranged(op, result),
            Notice::MovedPrivate { op, result } => self.workspace.on_moved_private(op, result),
            Notice::PinsEdited { op, result } => self.workspace.on_pins_edited(op, result),
            _ => unreachable!("only answers about a session reach `session_answer`"),
        }
        Redraw::All
    }

    fn pane_notice(&mut self, notice: Notice) -> Redraw {
        match notice {
            Notice::Pane { pane, event } => {
                self.pane_event(pane, event);
                return Redraw::Done;
            }
            Notice::Started { pane, result } => self.workspace.on_started(pane, result),
            Notice::AttachFailed { pane, why } => self.workspace.on_attach_failed(pane, why),
            Notice::Listed { machine, path, result } => self.workspace.on_listed(&machine, &path, result),
            Notice::Read { pane, result } => self.workspace.on_read(pane, result),
            Notice::Git { pane, machine, job, result } => self.workspace.on_git_done(pane, &machine, job, result),
            Notice::GitRead { machine, folder, result } => {
                return Redraw::all_if(self.workspace.on_git_read(&machine, &folder, result));
            }
            Notice::ShellRead { machine, terminal, result } => {
                return Redraw::all_if(self.workspace.on_shell_read(&machine, &terminal, result));
            }
            _ => unreachable!("only a pane's notices reach `pane_notice`"),
        }
        Redraw::All
    }

    /// What a pane's attachment heard: drawn in the window that shows it.
    fn pane_event(&mut self, pane: PaneId, event: yori_client::Event) {
        // A redraw comes with every attach and reattach, so after
        // the daemon restarts (`just install` does that after
        // installing the app): a newer build may be on disk.
        if matches!(event, yori_client::Event::Redraw(_)) {
            self.check_build();
        }
        // Panes in a tab that isn't shown feed their screens but draw
        // nothing; one shown is drawn in its own window, whichever
        // window is acted in.
        let layout = &self.workspace.layout;
        let window =
            layout.window_of_pane(pane).filter(|w| layout.active_in(*w).is_some_and(|t| t.root.contains(pane)));
        let output = matches!(event, yori_client::Event::Output(_));
        self.workspace.on_pane_event(pane, event);
        let Some(window) = window else { return };
        if output && self.pane_output(pane, window) {
            return;
        }
        self.redraw_in(window);
    }

    /// Output in a pane shown in `window`: its keys' echo marked, the window
    /// kept active while it's the focused pane, and a keypress's echo drawn
    /// in the next frame, now (`true`: drawn already).
    fn pane_output(&mut self, pane: PaneId, window: WindowId) -> bool {
        for key in self.keys.iter_mut().filter(|k| k.0 == pane) {
            key.2 = true;
        }
        if self.workspace.layout.active_in(window).map(|t| t.focus) == Some(pane) {
            self.active();
        }
        if self.typed.take_if(|(p, at)| *p == pane && at.elapsed() <= ECHO).is_some() {
            self.redraw_now_in(window);
            return true;
        }
        false
    }

    fn dialog_notice(&mut self, notice: Notice) -> Redraw {
        match notice {
            Notice::Connect(notice) => self.workspace.on_connect(notice),
            Notice::Share(notice) => self.workspace.on_share(notice),
            Notice::History(notice) => self.workspace.on_history(notice),
            Notice::Chat(notice) => self.workspace.on_chat(notice),
            Notice::Worktrees(notice) => self.workspace.on_worktrees(notice),
            _ => unreachable!("only a dialog's notices reach `dialog_notice`"),
        }
        Redraw::All
    }
}

/// What a notice's handler leaves to redraw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Redraw {
    /// Every window: the change shows in each one's sidebar.
    All,
    /// Nothing more: the handler redrew what it changed, or nothing
    /// changed.
    Done,
}

impl Redraw {
    /// Every window when something `changed`, else nothing more.
    fn all_if(changed: bool) -> Redraw {
        if changed { Redraw::All } else { Redraw::Done }
    }
}
