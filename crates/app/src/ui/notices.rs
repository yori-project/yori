//! What the client heard: a turn of its notices, each pane's queue a
//! bounded part, applied to the model; and whether a newer build has been
//! installed. Its own module as the client thread's way back in.

use super::App;
use super::frame_pacing::ECHO_FAST_PATH;
use crate::bridge::{Notice, NoticeGroup};
use crate::model::layout::{PaneId, WindowId};
use crate::model::workspace::Workspace;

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
        let w = &mut self.workspace;
        let shows = match notice.group() {
            NoticeGroup::Window => self.window_notice(notice),
            NoticeGroup::Daemon => daemon_notice(w, notice),
            NoticeGroup::Machine => machine_notice(w, notice),
            NoticeGroup::Files => files_notice(w, notice),
            NoticeGroup::Answer => answer_notice(w, notice),
            NoticeGroup::Feature => feature_notice(w, notice),
        };
        // A machine's, a session's or an agent's change shows in every
        // window's sidebar.
        if shows {
            self.redraw_all();
        }
    }

    /// The window's own notice: a pane's event, drawn in its own window,
    /// or one whose redraw it decides. Whether every window redraws.
    fn window_notice(&mut self, notice: Notice) -> bool {
        match notice {
            Notice::Handover(answer) => {
                self.workspace.on_handover(answer);
                true
            }
            Notice::Pane { pane, event } => {
                self.pane_notice(pane, event);
                false
            }
            Notice::Reach { machine, reach } => self.workspace.on_machine_reach(&machine, reach),
            Notice::Looked { .. } | Notice::GitRead { .. } | Notice::ShellRead { .. } => {
                read_notice(&mut self.workspace, notice)
            }
            Notice::UsageFacts { machine, facts } => {
                self.reporting.answered(&machine, facts);
                false
            }
            Notice::AppBridgeAsk(machine, ask, reply) => self.handle_app_bridge(machine, ask, reply),
            Notice::Sessions(list) => {
                self.workspace.on_sessions(list);
                self.check_build();
                true
            }
            Notice::MicStarted(pane, result) => {
                self.workspace.on_mic_started(pane, result);
                true
            }
            Notice::FileOp(op) => {
                self.handle_file_op_notice(op);
                true
            }
            other => unreachable!("{} isn't the window's own", other.kind()),
        }
    }

    fn handle_file_op_notice(&mut self, notice: crate::model::workspace::files::FileOpNotice) {
        let op = notice.op();
        let refused = self.workspace.on_file_op(notice).map(|e| e.message);
        if let Some(op) = op {
            self.field_answered(op, refused);
        }
    }
}

/// What was read on a machine for the model: whether every window redraws.
fn read_notice(w: &mut Workspace, notice: Notice) -> bool {
    match notice {
        Notice::Looked { machine, result } => w.on_looked(&machine, result),
        Notice::GitRead { machine, folder, result } => w.on_git_read(&machine, &folder, result),
        Notice::ShellRead { machine, terminal, result } => w.on_shell_read(&machine, &terminal, result),
        other => unreachable!("{} isn't something read on a machine", other.kind()),
    }
}

/// This machine's daemon, and the relays and paths it says, taken in by
/// the model as it is. Every window redraws.
fn daemon_notice(w: &mut Workspace, notice: Notice) -> bool {
    match notice {
        Notice::Connected { this, daemonless } => {
            if let Some((id, name)) = this {
                w.on_this_machine(id, name);
            }
            w.on_connected_mode(daemonless);
        }
        Notice::Unavailable(why) => w.on_unavailable(why),
        Notice::LocalConnection(connection) => w.on_local_connection(connection),
        Notice::LatestRelease(latest) => w.on_latest_release(latest),
        Notice::ThisRelay(relay) => w.machines.this_relay = relay,
        Notice::DirectPaths(direct_paths) => w.machines.direct_paths = direct_paths,
        Notice::RelaySet { machine, on, result } => w.on_relay_set(&machine, on, result),
        Notice::HomeRelaySet { machine, relay, result } => w.on_home_relay_set(&machine, relay, result),
        other => unreachable!("{} isn't the daemon's", other.kind()),
    }
    true
}

/// What the machines' daemons tell, taken in by the model as it is.
/// Every window redraws.
fn machine_notice(w: &mut Workspace, notice: Notice) -> bool {
    match notice {
        Notice::Machines(list) => w.on_machines(list),
        Notice::MachineConnected { machine, rtt } => {
            w.on_machine_connected(&machine);
            if let Some(m) = w.machines.get_mut(&machine) {
                m.live_rtt = Some(rtt);
            }
        }
        Notice::MachineSessions { machine, sessions } => w.on_machine_sessions(&machine, sessions),
        Notice::ChecksEnds { machine, checks } => w.on_checks_ends(&machine, checks),
        Notice::MicSupported(machine, supported) => w.on_mic_supported(machine, supported),
        Notice::SessionPrivacyKnown { machine, known } => w.on_session_privacy_known(&machine, known),
        Notice::Removed { machine, removal } => w.on_removed(&machine, removal),
        other => machine_card_notice(w, other),
    }
    true
}

/// What a machine's daemon says of its build, files, update, name or
/// removal.
fn machine_card_notice(w: &mut Workspace, notice: Notice) {
    match notice {
        Notice::Build { machine, build } => w.on_build(&machine, build, std::time::SystemTime::now()),
        Notice::OpenAsked(machine, asked) => w.on_app_action(&machine, asked),
        Notice::FilesNotRead { machine, told } => w.on_files_not_read(&machine, told, std::time::SystemTime::now()),
        Notice::HomeRelay { machine, relay } => w.on_home_relay(&machine, relay),
        Notice::Updated { machine, result } => w.on_updated(&machine, result),
        Notice::NotForgotten { machine, why } => w.on_not_forgotten(&machine, why),
        Notice::Named { machine, name, result } => w.on_named(&machine, &name, result),
        other => unreachable!("{} isn't a machine's", other.kind()),
    }
}

/// Pins, folders and a viewer's file, taken in by the model as they are.
/// Every window redraws.
fn files_notice(w: &mut Workspace, notice: Notice) -> bool {
    match notice {
        Notice::Pins { machine, pins } => w.on_machine_pins(&machine, pins),
        Notice::PinsEdited { op, result } => w.on_pins_edited(op, result),
        Notice::Listed { machine, path, asker, result } => w.on_listed(&machine, &path, asker, result),
        Notice::Read { pane, result } => w.on_read(pane, result),
        Notice::Written { pane, generation, result } => w.on_written(pane, generation, result),
        Notice::ViewerWork(done) => w.on_viewer_work(done),
        other => unreachable!("{} isn't the files'", other.kind()),
    }
    true
}

/// An answer to what the app asked of a terminal or the layout, taken in
/// by the model as it is. Every window redraws.
fn answer_notice(w: &mut Workspace, notice: Notice) -> bool {
    match notice {
        Notice::Arranged { op, result } => w.on_arranged(op, result),
        Notice::MovedPrivate { op, result } => w.on_moved_private(op, result),
        Notice::Started { pane, result } => w.on_started(pane, result),
        Notice::ForkRefused { pane, why } => w.on_fork_refused(pane, why),
        Notice::ForkUnknown { pane } => w.on_fork_unknown(pane),
        Notice::AttachFailed { pane, why } => w.on_attach_failed(pane, why),
        Notice::EndChecked { ending, outcome } => w.on_end_checked(ending, outcome),
        Notice::Kept(keep, result) => w.on_kept(keep, result),
        Notice::NotOpened(why) => w.say(why),
        other => unreachable!("{} isn't an answer", other.kind()),
    }
    true
}

/// A feature's own notice (a card, a panel, a tab), taken in by the model
/// as it is. Every window redraws.
fn feature_notice(w: &mut Workspace, notice: Notice) -> bool {
    match notice {
        Notice::Connect(notice) => w.on_connect(notice),
        Notice::Share(notice) => w.on_share(notice),
        Notice::History(notice) => w.on_history(notice),
        Notice::Chat(notice) => w.on_chat(notice),
        Notice::Worktrees(notice) => w.on_worktrees(notice),
        Notice::Forwards(notice) => w.on_forwards(notice),
        Notice::Setup(notice) => w.on_setup(notice, std::time::Instant::now()),
        Notice::Sandbox(notice) => w.on_sandbox(notice),
        other => tool_notice(w, other),
    }
    true
}

/// Git, SSH address and pane-queue notices routed through `Feature`.
fn tool_notice(w: &mut Workspace, notice: Notice) {
    match notice {
        Notice::Git { pane, machine, job, result } => w.on_git_done(pane, &machine, job, result),
        Notice::GitChecked { machine, result } => w.on_git_checked(&machine, result),
        Notice::SshSet { machine, ssh, result } => w.on_ssh_set(&machine, ssh, result),
        Notice::BrowserAsk { machine, ask } => w.on_browser_ask(machine, ask),
        Notice::BrowserCdpOpen { machine, open } => w.on_browser_cdp_open(machine, open),
        Notice::BrowserCdpClosed { machine, cdp_id } => w.on_browser_cdp_closed(machine, cdp_id),
        Notice::BrowserCdpNewPage(req) => w.on_browser_cdp_new_page(req),
        Notice::TailRemoteProbed { pane, probe_gen, status } => w.on_remote_desktop_probe(pane, probe_gen, status),
        // The bridge keeps a pane's queue itself.
        Notice::Queue { .. } => {}
        other => unreachable!("{} isn't a feature's", other.kind()),
    }
}

impl App {
    /// A pane's event. A redraw comes with every attach and reattach, so
    /// after the daemon restarts (`just install` does that after
    /// installing the app): a newer build may be on disk. Panes in a tab
    /// that isn't shown feed their screens but draw nothing; one shown is
    /// drawn in its own window, whichever window is acted in.
    fn pane_notice(&mut self, pane: PaneId, event: yori_client::Event) {
        if matches!(event, yori_client::Event::Redraw(_)) {
            self.check_build();
        }
        let shown = self.workspace.shown_where(pane);
        let output = matches!(event, yori_client::Event::Output(_));
        self.workspace.on_pane_event(pane, event);
        for (window, pane) in shown {
            self.pane_told(window, pane, output);
        }
    }

    /// `pane`, which `window` shows, heard something, and `output` if so.
    fn pane_told(&mut self, window: WindowId, pane: PaneId, output: bool) {
        if output {
            for key in self.keys.iter_mut().filter(|k| k.0 == pane) {
                key.2 = true;
            }
            if self.workspace.chosen_pane_in(window) == Some(pane) {
                self.active();
            }
            // A keypress's echo: drawn in the next frame, now. Consuming
            // `self.typed` caps this to one immediate frame per keypress so
            // bulk output floods remain paced to display refresh.
            if self.typed.take_if(|(p, at)| *p == pane && at.elapsed() <= ECHO_FAST_PATH).is_some() {
                self.redraw_now_in(window);
                return;
            }
        }
        self.redraw_in(window);
    }
}
