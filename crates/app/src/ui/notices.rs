//! What the client heard: a turn of its notices, each pane's queue a
//! bounded part, applied to the model; and whether a newer build has been
//! installed. Its own module as the client thread's way back in.

use super::App;
use super::frame_pacing::ECHO;
use crate::bridge::Notice;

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
        match notice {
            Notice::Connected { this } => {
                if let Some((id, name)) = this {
                    self.workspace.on_this_machine(id, name);
                }
                self.workspace.on_connected();
            }
            Notice::Machines(list) => self.workspace.on_machines(list),
            Notice::Reach { machine, reach } => {
                if !self.workspace.on_machine_reach(&machine, reach) {
                    return;
                }
            }
            Notice::MachineConnected { machine, rtt } => {
                self.workspace.on_machine_connected(&machine);
                if let Some(m) = self.workspace.machines.get_mut(&machine) {
                    m.live_rtt = Some(rtt);
                }
            }
            Notice::Build { machine, build } => self.workspace.on_build(&machine, build, std::time::SystemTime::now()),
            Notice::FilesNotRead { machine, told } => {
                self.workspace.on_files_not_read(&machine, told, std::time::SystemTime::now())
            }
            Notice::Updated { machine, result } => self.workspace.on_updated(&machine, result),
            Notice::LatestRelease(latest) => self.workspace.on_latest_release(latest),
            Notice::ThisRelay(relay) => self.workspace.machines.this_relay = relay,
            Notice::RelaySet { machine, on, result } => self.workspace.on_relay_set(&machine, on, result),
            Notice::DirectPaths(direct_paths) => self.workspace.machines.direct_paths = direct_paths,
            Notice::MachineSessions { machine, sessions } => self.workspace.on_machine_sessions(&machine, sessions),
            Notice::Pins { machine, pins } => self.workspace.on_machine_pins(&machine, pins),
            Notice::NotForgotten { machine, why } => self.workspace.on_not_forgotten(&machine, why),
            Notice::Named { machine, name, result } => self.workspace.on_named(&machine, &name, result),
            Notice::Connect(notice) => self.workspace.on_connect(notice),
            Notice::Share(notice) => self.workspace.on_share(notice),
            Notice::History(notice) => self.workspace.on_history(notice),
            Notice::Chat(notice) => self.workspace.on_chat(notice),
            Notice::Worktrees(notice) => self.workspace.on_worktrees(notice),
            Notice::Git { pane, machine, job, result } => self.workspace.on_git_done(pane, &machine, job, result),
            Notice::Arranged { op, result } => self.workspace.on_arranged(op, result),
            Notice::MovedPrivate { op, result } => self.workspace.on_moved_private(op, result),
            Notice::Listed { machine, path, result } => self.workspace.on_listed(&machine, &path, result),
            Notice::Read { pane, result } => self.workspace.on_read(pane, result),
            Notice::PinsEdited { op, result } => self.workspace.on_pins_edited(op, result),
            Notice::Unavailable(why) => self.workspace.on_unavailable(why),
            Notice::Sessions(list) => {
                self.workspace.on_sessions(list);
                self.check_build();
            }
            Notice::Started { pane, result } => self.workspace.on_started(pane, result),
            Notice::AttachFailed { pane, why } => self.workspace.on_attach_failed(pane, why),
            Notice::Pane { pane, event } => {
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
                if output {
                    for key in self.keys.iter_mut().filter(|k| k.0 == pane) {
                        key.2 = true;
                    }
                    if self.workspace.layout.active_in(window).map(|t| t.focus) == Some(pane) {
                        self.active();
                    }
                    // A keypress's echo: drawn in the next frame, now.
                    if self.typed.take_if(|(p, at)| *p == pane && at.elapsed() <= ECHO).is_some() {
                        self.redraw_now_in(window);
                        return;
                    }
                }
                self.redraw_in(window);
                return;
            }
            Notice::EndChecked { ending, outcome } => self.workspace.on_end_checked(ending, outcome),
            Notice::ChecksEnds { machine, checks } => self.workspace.on_checks_ends(&machine, checks),
            Notice::Removed { machine, removal } => self.workspace.on_removed(&machine, removal),
            Notice::Kept(keep, result) => self.workspace.on_kept(keep, result),
            Notice::NotOpened(why) => self.workspace.say(why),
            Notice::SshSet { machine, ssh, result } => self.workspace.on_ssh_set(&machine, ssh, result),
            Notice::Looked { machine, result } => {
                if !self.workspace.on_looked(&machine, result) {
                    return;
                }
            }
            Notice::GitChecked { machine, result } => self.workspace.on_git_checked(&machine, result),
            Notice::GitRead { machine, folder, result } => {
                if !self.workspace.on_git_read(&machine, &folder, result) {
                    return;
                }
            }
            Notice::ShellRead { machine, terminal, result } => {
                if !self.workspace.on_shell_read(&machine, &terminal, result) {
                    return;
                }
            }
            // The bridge keeps a pane's queue itself.
            Notice::Queue { .. } => {}
        }
        // A machine's, a session's or an agent's change shows in every
        // window's sidebar.
        self.redraw_all();
    }
}
