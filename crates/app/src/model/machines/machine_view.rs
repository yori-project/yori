//! One machine as the sidebar shows it: what it is to this home, how it is reached, its sessions and its pins.

use super::{FilesShown, MachineId, Reach, SessionView, Told};
use crate::language::messages::{machines, words};
use crate::language::{Said, Theirs};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use yori_client::{Build, FilesNotRead, GivenSession, Pins, Role, SessionId};

/// A release as a hover says it: with a `v`, `v0.3.0`.
pub fn version_short(release: &str) -> String {
    let release = release.strip_prefix('v').unwrap_or(release);
    format!("v{release}")
}

/// What a machine is to this home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// This machine.
    Local,
    /// One this home is an Owner of: listed under "Machines".
    Owner,
    /// One that gives this home roles in some of its sessions: those are
    /// listed under "Shared with you", with the names it last gave.
    Shared(Vec<GivenSession>),
}

/// One machine, as the sidebar shows it.
#[derive(Debug, Clone)]
pub struct MachineView {
    /// Which machine.
    pub id: MachineId,
    /// Its name here (this home's label for it; this machine's own name).
    pub name: String,
    /// What it is to this home.
    pub kind: Kind,
    /// Where it is dialed, for the row's tooltip.
    pub addresses: Vec<String>,
    /// How this home reaches it over SSH to open its folders in an editor, as
    /// its daemon last listed it.
    pub ssh: Option<yori_client::SshAddress>,
    /// How it is reached now.
    pub reach: Reach,
    /// Its sessions, as its client last listed them, or as the launch cache
    /// kept them until it lists; kept (shown dimmed) while it isn't
    /// answering.
    pub sessions: Vec<SessionView>,
    /// O(1) index of session ids by session name, refreshed whenever `sessions` changes.
    pub(crate) sessions_by_name: HashMap<String, Vec<SessionId>>,
    /// Whether a list has come from it since the app opened.
    pub listed: bool,
    pub(crate) session_privacy_known: bool,
    /// Whether this machine's daemon advertises the `"mic"` capability.
    pub mic_supported: bool,
    /// Its pins and groups (for an Owner of it), as its client last said.
    pub pins: Option<Pins>,
    /// Its latest round trip in microseconds, kept by its client without
    /// waking the window: a frame drawn anyway shows it, and only a real
    /// change (a tenth and 2 ms) draws one.
    pub live_rtt: Option<Arc<std::sync::atomic::AtomicU64>>,
    /// Its daemon's build, as its client is told it ([`MachineView::build`]).
    pub build_told: Told<Build>,
    /// The files its daemon didn't read, as its client is told them
    /// ([`MachineView::files_shown`]).
    pub files_not_read: Told<FilesNotRead>,
    /// Its home relay and whether this home dials it there, or why it has
    /// none, as this home's daemon lists it; `None` while it told nothing.
    pub relay: Option<Result<yori_client::MachineRelay, yori_client::NoRelay>>,
    /// Its home relay as its own daemon told this app directly (when
    /// connected as an owner): full configured address, `y1:` address, and
    /// whether it is custom (`network.relay` set in `config.toml`) or default.
    pub home_relay: Option<Result<yori_client::HomeRelay, yori_client::NoRelay>>,
    /// When a client of this home last reached it, as this home's daemon
    /// last listed it: kept across the
    /// app's and the daemons' restarts, so its row says "offline · seen 2
    /// days ago" before this run has reached it. `None` if none has.
    pub last_seen: Option<SystemTime>,
    /// True when this machine is the local hardware-isolated sandbox VM
    /// (blocks unsolicited OSC 52 clipboard writes and uses isolated browser
    /// profiles).
    pub is_sandbox: bool,
    /// Authoritative `is_sandbox` flag last reported by the daemon's `MachineList`.
    pub(crate) daemon_is_sandbox: bool,
}

impl MachineView {
    pub(super) fn new(id: MachineId, name: String, kind: Kind, addresses: Vec<String>) -> MachineView {
        let reach = if kind == Kind::Local { Reach::Local } else { Reach::Connecting };
        MachineView {
            id,
            name,
            kind,
            addresses,
            ssh: None,
            reach,
            sessions: Vec::new(),
            sessions_by_name: HashMap::new(),
            listed: false,
            session_privacy_known: false,
            mic_supported: false,
            pins: None,
            live_rtt: None,
            build_told: Told::default(),
            files_not_read: Told::default(),
            relay: None,
            home_relay: None,
            last_seen: None,
            is_sandbox: false,
            daemon_is_sandbox: false,
        }
    }

    /// How it is reached, as drawn now: connected, with its latest round
    /// trip; the one it was told with while its client has kept none yet
    /// (0: a round trip is never nothing). Offline, since the later of when
    /// this run's client last heard it and when this home's daemon says a
    /// client of the home last reached it ([`MachineView::last_seen`]).
    pub fn shown_reach(&self) -> Reach {
        let live = self.live_rtt.as_ref().map(|r| r.load(std::sync::atomic::Ordering::Relaxed)).filter(|&r| r > 0);
        match (&self.reach, live) {
            (Reach::Online { path, .. }, Some(rtt)) => {
                Reach::Online { rtt: Duration::from_micros(rtt), path: path.clone() }
            }
            (Reach::Offline { why, silent, last_seen }, _) => {
                Reach::Offline { why: why.clone(), silent: *silent, last_seen: (*last_seen).max(self.last_seen) }
            }
            (reach, _) => reach.clone(),
        }
    }

    /// Its row's meta text now ([`Reach::meta`], with the latest round trip).
    pub fn meta(&self, now: SystemTime) -> Option<Said> {
        self.shown_reach().meta(now)
    }

    /// Its row's meta text while hovered ([`Reach::meta_short`]).
    pub fn meta_short(&self, now: SystemTime) -> Option<Said> {
        self.shown_reach().meta_short(now)
    }

    /// Its state in words now ([`Reach::words`], with the latest round trip).
    pub fn words(&self, now: SystemTime) -> Said {
        self.shown_reach().words(now)
    }

    /// The name its row shows: "This machine" for the one
    /// the app runs on, else its name here.
    pub fn label(&self) -> Said {
        if self.kind == Kind::Local { machines::this().into() } else { Theirs::name(&self.name).into() }
    }

    /// [`Reach::detail`], with the latest round trip.
    pub fn detail(&self, now: SystemTime) -> Option<Said> {
        self.shown_reach().detail(now)
    }

    /// Its row's tooltip: only how it is reached and which Yori
    /// it runs. Connected, its path: `direct · LAN · 2
    /// ms · v0.3.0`, `through relay.example.org · 142 ms · v0.3.0`, and
    /// with direct paths off that they are, and nothing after; this machine, its real
    /// name and version (`mac-studio · v0.3.0`); otherwise the last
    /// version known, then why for one that failed with an error or doesn't
    /// trust this machine (`v0.3.0 · connection refused`), but not for one
    /// just offline, nothing answering. None when
    /// there is nothing to say. The fingerprint and addresses are on its
    /// card in Settings.
    pub fn tooltip(&self, direct_paths: yori_client::DirectPaths) -> Option<Said> {
        let mut version = self.version();
        let lead = match self.shown_reach() {
            Reach::Local => Some(Theirs::name(&self.name).into()),
            Reach::Online { rtt, path } => {
                let (lead, shows) = crate::model::machine_path::row_lead(&path, rtt, direct_paths);
                if shows == crate::model::machine_path::ShowsVersion::No {
                    version = None;
                }
                Some(lead)
            }
            _ => None,
        };
        let why = match &self.reach {
            Reach::Offline { why, silent: false, .. } | Reach::NotTrusted { why } if !why.is_empty() => {
                Some(Said::AsSent(why.clone()))
            }
            _ => None,
        };
        [lead, version, why].into_iter().flatten().reduce(|said, next| words::joined(said, next).into())
    }

    /// The rail's tooltip: its machines show only two
    /// letters, so the row's name first, then the row's tooltip
    /// (`build · 18 ms · v0.3.0`; `This machine · v0.3.0`).
    pub fn rail_tooltip(&self, direct_paths: yori_client::DirectPaths) -> Said {
        let rest = if self.kind == Kind::Local { self.version() } else { self.tooltip(direct_paths) };
        match rest {
            Some(rest) => words::joined(self.label(), rest).into(),
            None => self.label(),
        }
    }

    /// The Yori it runs, in short, where it is known: "v0.3.0".
    fn version(&self) -> Option<Said> {
        self.build().map(|b| Theirs::release(version_short(&b.release)).into())
    }

    /// Replace this machine's sessions and refresh its O(1) name index.
    pub fn set_sessions(&mut self, sessions: Vec<SessionView>) {
        self.sessions_by_name.clear();
        for session in &sessions {
            self.sessions_by_name.entry(session.name.clone()).or_default().push(session.id.clone());
        }
        self.sessions = sessions;
    }

    /// A machine as the launch cache kept it: its
    /// last sessions and pins, not listed since launch (shown dimmed and
    /// read-only), being dialed.
    pub fn cached(
        id: MachineId,
        name: String,
        shared: bool,
        sessions: Vec<SessionView>,
        pins: Option<Pins>,
    ) -> MachineView {
        let kind = if shared { Kind::Shared(Vec::new()) } else { Kind::Owner };
        let mut view = MachineView::new(id, name, kind, Vec::new());
        view.set_sessions(sessions);
        view.pins = pins;
        view
    }

    /// Its daemon's build as its card shows it: as its connection's
    /// welcome says it while it is reached, else as last said.
    pub fn build(&self) -> Option<&Build> {
        self.build_told.shown(self.reached_for(self.build_told.now().is_some()))
    }

    /// The files its daemon didn't read, as its card shows them: as said
    /// now while it is reached, else as last seen.
    pub fn files_shown(&self) -> Option<FilesShown> {
        super::files_not_read::shown(&self.files_not_read, self.reached_for(self.files_not_read.now().is_some()))
    }

    /// What leads its files as last seen: when they stopped being current,
    /// worded as its card's meta line words a time. Another machine's is
    /// when it was last reached, while it is offline; this machine's, when
    /// its connection was lost.
    pub fn files_as_last_seen(&self, now: SystemTime) -> Said {
        let when = match self.shown_reach() {
            Reach::Offline { last_seen, .. } => last_seen,
            Reach::Local => self.files_not_read.lost(),
            _ => None,
        };
        super::files_not_read::as_last_seen(super::reach::seen(when, now))
    }

    /// Whether what its client is told now is what its card shows,
    /// `told_now` saying whether it is told anything now. Another machine:
    /// while it answers. This machine's reach is always local, and the
    /// app's own connection to its daemon stays connected across the
    /// client's reconnects (a restart, an update, a stop), so nothing but
    /// what its client is told says whether its daemon is reached now.
    fn reached_for(&self, told_now: bool) -> bool {
        if self.kind == Kind::Local { told_now } else { self.reach.answers() }
    }

    /// Its home relay, when it told one.
    pub fn relay_at(&self) -> Option<&yori_client::MachineRelay> {
        self.relay.as_ref().and_then(|relay| relay.as_ref().ok())
    }

    /// Whether this home is only a member here (its sessions are under
    /// "Shared with you").
    pub fn is_shared(&self) -> bool {
        matches!(self.kind, Kind::Shared(_))
    }

    /// The sessions under "Shared with you" for this machine: those its
    /// client lists once it has listed (it lists only the ones this home
    /// is a member of), else the ones the trust store names, each with
    /// this home's role there.
    pub fn shared_sessions(&self) -> Vec<SharedRow> {
        let Kind::Shared(given) = &self.kind else { return Vec::new() };
        // It refused this home's key: the access is gone, and so are its rows.
        if matches!(self.reach, Reach::NotTrusted { .. }) {
            return Vec::new();
        }
        let role = |id: &yori_client::SessionId| given.iter().find(|g| &g.session == id).map(|g| g.role);
        if self.listed {
            self.sessions
                .iter()
                .map(|s| SharedRow { session: s.id.clone(), name: s.name.clone(), role: role(&s.id) })
                .collect()
        } else {
            given
                .iter()
                .map(|g| SharedRow {
                    session: g.session.clone(),
                    name: g.name.clone().unwrap_or_else(|| g.session.to_string()),
                    role: Some(g.role),
                })
                .collect()
        }
    }
}

/// One row under "Shared with you".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedRow {
    /// The session, by its id there.
    pub session: yori_client::SessionId,
    /// Its name.
    pub name: String,
    /// This home's role there, when known.
    pub role: Option<Role>,
}
