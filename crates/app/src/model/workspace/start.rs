//! A new workspace, and how it restores what `window-state.json` kept: the window,
//! the strip and the files at once, a session's tabs once this machine has
//! listed its sessions.

use super::super::blocks::Block;
use super::super::connect::Connect;
use super::super::keymap::Keymap;
use super::super::layout::{Layout, WindowId};
use super::super::machines::{MachineId, Machines, Place};
use super::super::panes::Panes;
use super::super::persist::Saved;
use super::super::run::Run;
use super::super::settings::LocalEcho;
use super::agents_view::AgentsView;
use super::bell::{AgentSounds, Sounds};
use super::echo::Echo;
use super::machine_settings::{MachineSettings, Section};
use super::notify::Notifications;
use super::section_menu::SectionMenu;
use super::tabs;
use super::windows::WindowState;
use super::{Daemon, SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN, Workspace};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use yori_client::{SessionId, TerminalId, TerminalState};

impl Workspace {
    /// A window with no tabs yet, restoring `saved` once the daemon has
    /// listed its sessions.
    pub fn new(keymap: Keymap, saved: Option<Saved>, machine: String, home: Option<PathBuf>) -> Workspace {
        let remote_only = crate::paths::remote_only_mode();
        let quick_start_pending = !remote_only && saved.as_ref().is_none_or(|s| s.window.quick_start_pending);
        let preferred_agent_asked = saved.as_ref().is_some_and(|s| s.window.preferred_agent_asked);
        let first_window = initial_window(saved.as_ref(), quick_start_pending);
        let (machines, sandbox) = initial_machines_and_sandbox(machine, saved.as_ref());
        let before = saved.as_ref().filter(|s| !s.tabs.is_empty()).map(|s| (s.tabs.clone(), s.active));
        let mut w = Workspace {
            layout: Layout::new(),
            panes: Panes::default(),
            browsers: super::super::browser::state::BrowserState::default(),
            machines,
            sandbox,
            daemon: Daemon::Connecting,
            local_connection: None,
            working_since: HashMap::new(),
            kept: Vec::new(),
            tabbed: std::collections::BTreeSet::new(),
            cache_writes: BTreeSet::new(),
            cache_forgets: BTreeSet::new(),
            forgotten: BTreeMap::new(),
            strip: tabs::Strip::default(),
            held_listings: Default::default(),
            ended_news: Default::default(),
            home,
            problems: Vec::new(),
            local_echo: LocalEcho::Remote,
            keep_terminals: true,
            open_links_in: super::super::settings::LinkBrowser::Yori,
            new_build: false,
            keymap,
            snippets: Default::default(),
            quick_actions: Default::default(),
            effects: Vec::new(),
            windows: BTreeMap::from([(super::super::layout::WindowId::FIRST, first_window)]),
            raise: None,
            terminal_windows: HashMap::new(),
            connect_window: None,
            version: 0,
            told_looking: BTreeSet::new(),
            layout_changed: false,
            before,
            restored: false,
            pasting: None,
            machine_changes: 0,
            editor_opens: 0,
            #[cfg(test)]
            replies_at: None,
            recent: Vec::new(),
            extensions: Vec::new(),
            settings_tab: None,
            languages: Arc::default(),
            language_font: Default::default(),
            themes: vec![("dark".into(), "Yori Dark".into()), ("light".into(), "Yori Light".into())],
            files: super::super::files::Files::default(),
            viewers: BTreeMap::new(),
            viewer_tabs: Vec::new(),
            presentation: Default::default(),
            recent_places: Vec::new(),
            copy_out: None,
            connect: Connect::default(),
            changes: BTreeMap::new(),
            diff_layout: saved.as_ref().map(|s| s.window.diff_layout()).unwrap_or_default(),
            history: BTreeMap::new(),
            resumes: BTreeMap::new(),
            worktrees: super::super::worktrees::Tabs::default(),
            git: super::super::git::Git::default(),
            catalog: super::super::catalog::Catalog::shipped(),
            installs: super::super::catalog::Installs::default(),
            own_icons: super::super::own_icons::OwnIcons::default(),
            agents_seen: HashMap::new(),
            reporters_seen: HashMap::new(),
            echo: Echo::default(),
            mic: Default::default(),
            agent_starts: saved.as_ref().map(agent_starts).unwrap_or_default(),
            editor: None,
            agent: None,
            bell_sound: None,
            agent_sounds: AgentSounds::default(),
            sounds: Sounds::default(),
            notifications: Notifications::default(),
            bell_asks: BTreeMap::new(),
            settings_section: Section::General,
            settings_menu: SectionMenu::Idle,
            layouts: super::layouts::Layouts::default(),
            settings_scroll: 0.0,
            settings_page: 0.0,
            settings_most: 0.0,
            machine_settings: MachineSettings::default(),
            invitations: BTreeMap::new(),
            pending_questions: Vec::new(),
            next_ask: 0,
            access_reads: BTreeMap::new(),
            next_read: 0,
            agents_view: initial_agents_view(saved.as_ref()),
            chats: Default::default(),
            shells_cache: Default::default(),
            quick_start_pending,
            preferred_agent_asked,
        };
        w.restore_saved_if(saved.as_ref());
        w
    }

    fn restore_saved_if(&mut self, saved: Option<&Saved>) {
        if let Some(saved) = saved {
            self.restore_saved(saved);
        }
    }
}

fn initial_machines_and_sandbox(
    machine: String,
    saved: Option<&Saved>,
) -> (Machines, super::super::sandbox::SandboxModel) {
    let saved_vis = saved.and_then(|s| s.window.sandbox_visibility.as_ref());
    let saved_id = saved.and_then(|s| s.window.sandbox_id.as_deref());
    let sandbox = super::super::sandbox::SandboxModel::load_initial(saved_vis, saved_id);
    let mut machines = initial_machines(machine, saved);
    machines.sandbox_hides_local = sandbox.hides_local();
    machines.sandbox_blocks_local_launch = sandbox_routing_pending(&sandbox);
    machines.set_sandbox_id(sandbox.machine_id());
    (machines, sandbox)
}

impl Workspace {
    fn restore_saved(&mut self, saved: &Saved) {
        self.restore_strip(saved);
        self.restore_closes(saved);
        self.layouts.warned.clone_from(&saved.window.warned_layouts);
        self.layouts.low_contrast.clone_from(&saved.window.low_contrast);
        self.restore_windows(saved);
        self.restore_files(saved);
        self.restore_browsers(saved);
        self.machine_settings.setup.shown.clone_from(&saved.window.setup_shown);
    }

    /// What `window-state.json` kept of files: which machines show their
    /// folders, hidden files, collapsed groups, and the viewer tabs, each
    /// read once its machine lists its sessions.
    fn restore_files(&mut self, saved: &Saved) {
        let f = &saved.files;
        self.files.toggled = f.folders.iter().cloned().map(MachineId::new).collect();
        for (m, path) in &f.folder_homes {
            if let Ok(normalized) = super::super::files::normalize_default_folder(path)
                && !normalized.is_empty()
            {
                self.files.default_homes.insert(MachineId::new(m.clone()), normalized);
            }
        }
        for m in &f.hidden {
            self.files.tree(&MachineId::new(m.clone())).hidden = true;
        }
        for g in &f.collapsed {
            if let Some(id) = yori_client::GroupId::parse(&g.group) {
                self.files.collapsed.insert((MachineId::new(g.machine.clone()), id));
            }
        }
        for v in f.viewers.iter().take(super::super::viewer::MAX_VIEWERS) {
            let place = v.session.clone().map(|s| Place::new(MachineId::new(v.machine.clone()), SessionId::new(s)));
            let pane = self.layout.new_pane_id();
            let tab = self.layout.new_tab_id();
            if let Some(window) = v.window.as_deref().and_then(WindowId::parse) {
                self.layout.place(tab, window);
            }
            self.viewers.insert(
                pane,
                super::super::viewer::Viewer::new(MachineId::new(v.machine.clone()), v.path.clone(), place),
            );
            self.viewer_tabs.push((tab, pane));
        }
    }

    /// Once this machine has listed its sessions: part 1's tabs move into
    /// their structures, and a first tab is due if there is none.
    pub(super) fn restore_if_ready(&mut self) {
        if self.restored
            || self.win().geometry.is_none()
            || self.daemon != Daemon::Connected
            || !self.machines.local().listed
            || !self.sandbox.initial_loaded
        {
            return;
        }
        self.restored = true;
        if let Some((tabs, active)) = self.before.take() {
            self.migrate(&tabs, active);
        }
        self.rebuild();
        self.send_ops();
        self.strip.endings.first_tab_due = !self.machines.remote_only;
        self.settle_kept_selections();
        self.keep_machines();
    }

    pub(super) fn should_defer_default_shell(&self) -> bool {
        sandbox_routing_pending(&self.sandbox)
    }

    /// With no tab at all a launch opens one, with a new terminal in the home
    /// folder, once no close of the last run can bring one back.
    pub(super) fn open_first_tab_if_due(&mut self) {
        if !self.strip.endings.first_tab_due || self.strip.endings.may_bring_back() {
            return;
        }
        self.strip.endings.first_tab_due = false;
        let has_panes = self.has_block(self.layout.current(), Block::Panes);
        if has_panes && self.layout.tabs().iter().all(|t| self.is_own_tab(t.stored_focus())) {
            let local_lost = matches!(self.local_connection, Some(yori_client::Connection::Lost));
            if self.should_defer_default_shell()
                || (self.new_session(Run::Shell).is_err() && (self.sandbox.hides_local() || local_lost))
            {
                self.sandbox.deferred_default_shell = true;
            }
        }
    }

    pub(super) fn listed_terminal(&self, machine: &MachineId, id: &TerminalId) -> Option<(SessionId, TerminalState)> {
        self.sessions_of(machine)
            .iter()
            .find_map(|s| s.terminals.iter().find(|t| &t.id == id).map(|t| (s.id.clone(), t.state.clone())))
    }
}

/// True when `SandboxOnly` mode must keep implicit launches off the host while
/// awaiting an initial snapshot, active start/restart transition, or live ID.
pub(super) fn sandbox_routing_pending(sb: &super::super::sandbox::SandboxModel) -> bool {
    use super::super::sandbox::HostVisibility;
    sb.supported && sb.visibility == HostVisibility::SandboxOnly && !sb.watch_stopped && sandbox_awaiting_routing(sb)
}

fn sandbox_awaiting_routing(sb: &super::super::sandbox::SandboxModel) -> bool {
    use super::super::sandbox::SandboxOperation;
    !sb.snapshot_received
        || sb.pending_rpcs > 0
        || sb.pending_operation_id.is_some()
        || matches!(sb.active_operation, Some(SandboxOperation::Start | SandboxOperation::Restart))
        || sandbox_phase_awaiting_routing(sb)
}

fn sandbox_phase_awaiting_routing(sb: &super::super::sandbox::SandboxModel) -> bool {
    use super::super::sandbox::SandboxPhase;
    match sb.phase {
        SandboxPhase::Starting | SandboxPhase::Authenticating => true,
        SandboxPhase::Stopping => sb.busy || sb.active_operation.is_some(),
        SandboxPhase::Unknown
        | SandboxPhase::SupervisorUnreachable
        | SandboxPhase::IdentityMismatch
        | SandboxPhase::RecoveryRequired
        | SandboxPhase::Error => sb.config.enabled,
        SandboxPhase::Running => sb.config.enabled && sb.live_verified_id.is_none(),
        _ => false,
    }
}

/// The first window's geometry, sidebar and initial quick start state.
fn initial_window(saved: Option<&Saved>, quick_start_pending: bool) -> WindowState {
    let (window, window_position, sidebar_width, sidebar_visible) = match saved {
        Some(s) => (
            (s.window.width.max(640.0), s.window.height.max(400.0)),
            s.window.x.zip(s.window.y),
            s.window.sidebar_width.clamp(SIDEBAR_MIN, SIDEBAR_MAX),
            s.window.sidebar_visible,
        ),
        None => ((1440.0, 900.0), None, SIDEBAR_DEFAULT, true),
    };
    WindowState {
        window,
        window_position,
        sidebar_visible,
        sidebar_width,
        quick_start: quick_start_pending.then(super::super::quick_start::QuickStart::new),
        ..WindowState::blank()
    }
}

/// How often each agent was started on each machine, from `saved`.
fn agent_starts(saved: &Saved) -> BTreeMap<MachineId, BTreeMap<String, u32>> {
    saved.window.agent_starts.iter().map(|(m, c)| (MachineId::new(m.clone()), c.clone())).collect()
}

/// This device's machines state restored from `saved`.
fn initial_machines(machine: String, saved: Option<&Saved>) -> Machines {
    let mut machines = Machines::new(machine);
    if let Some(s) = saved {
        machines.star = s.window.star.clone().map(MachineId::new);
        machines.order = s.window.machine_order.iter().cloned().map(MachineId::new).collect();
        machines.collapsed = s.window.collapsed.iter().cloned().map(MachineId::new).collect();
        machines.known = s.window.known_machines.iter().cloned().map(MachineId::new).collect();
    }
    machines
}

fn initial_agents_view(saved: Option<&Saved>) -> AgentsView {
    AgentsView {
        order: saved.map(|s| s.window.agents_order()).unwrap_or_default(),
        mine_only: saved.is_some_and(|s| s.window.agents_mine_only),
        ..AgentsView::default()
    }
}
