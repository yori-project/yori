//! Updating a machine from its card: what an update asks, the
//! versions compared, whether the card offers one, the update run and what it
//! came to.

use super::super::{Effect, Workspace};
use super::Said;
use crate::model::machines::{Kind, MachineId, MachineView, Reach};
use crate::model::run::Run;
use yori_client::SshAddress;

/// The most a card's version field holds, in characters.
pub const MAX_VERSION_TYPED: usize = 32;

/// What an update asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    /// The same version as this machine: `yori connect` again, which
    /// installs this machine's release (or its local build) over SSH.
    Match,
    /// A release, the latest if none: `yori update [<version>]` there
    /// (over SSH) or here.
    To(Option<String>),
}

/// How an update under way runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Updating {
    /// Asked of the machine's own daemon (`Update`): no tab.
    Daemon,
    /// In a terminal of its own on this machine (over SSH, or `yori
    /// update` for a daemon too old to be asked).
    Tab(crate::model::layout::PaneId),
}

/// How a machine's version compares with this machine's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compared {
    /// Not known yet (it hasn't been reached, or doesn't say).
    Unknown,
    /// The same release: of the same commit (a local build of it counts),
    /// or both released, whatever their commits.
    Same,
    /// An older release than this machine's.
    Behind,
    /// Another build: newer, or the same release of another commit where
    /// either is a local build.
    Different,
}

impl Compared {
    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            Compared::Unknown => "unknown",
            Compared::Same => "same",
            Compared::Behind => "behind",
            Compared::Different => "different",
        }
    }

    /// Compare `theirs` with `this` (versions as daemons say them). One
    /// signed release holds the app and the daemon, built from two
    /// repositories, so two released builds of it say two commits and are
    /// still the same release.
    pub fn of(this: Option<&str>, theirs: Option<&str>) -> Compared {
        let (Some(this), Some(theirs)) = (this, theirs) else { return Compared::Unknown };
        let (a, b) = (yori_version::Version::parse(this), yori_version::Version::parse(theirs));
        if a.release == b.release && (a.commit == b.commit || (a.released && b.released)) {
            return Compared::Same;
        }
        let number = |v: &str| -> (u64, u64, u64) {
            let mut p = v.split('.').map(|n| n.parse().unwrap_or(0));
            (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0))
        };
        if number(b.release) < number(a.release) { Compared::Behind } else { Compared::Different }
    }
}

/// A version as a card shows it: `0.2.0 (a1b2c3d)`.
pub fn version_shown(version: &str) -> String {
    yori_version::Version::parse(version).shown()
}

/// Whether `text` is a version to update to: empty (the latest) or
/// `major.minor.patch`, a leading `v` allowed. Otherwise why not.
pub fn version_problem(text: &str) -> Option<String> {
    let v = text.trim();
    let v = v.strip_prefix('v').unwrap_or(v);
    if v.is_empty() {
        return None;
    }
    let parts: Vec<&str> = v.split('.').collect();
    let ok = parts.len() == 3
        && parts.iter().all(|p| !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit()));
    (!ok).then(|| {
        format!("{text:?} isn't a version: give one as major.minor.patch, like 0.2.0, or nothing for the latest")
    })
}

/// The version this app is (`0.2.0+a1b2c3d`): what every machine is
/// compared with, but in a harness build
/// given [`TEST_APP_RELEASE`].
pub fn app_version() -> &'static str {
    yori_version::stamped!()
}

/// The environment variable naming the release the scenario harness tests
/// this app with (the harness's only).
pub const TEST_APP_RELEASE: &str = "YORI_TEST_APP_RELEASE";

/// The release [`TEST_APP_RELEASE`]'s value names (`0.4.38+acc8b52`), read
/// only by a build with the scenario harness's `harness` feature: its machines
/// are compared with that release in place of the app's own version, as people
/// running one release see them, while the app is a local build tested against
/// a released daemon. The shipped app never reads it.
pub fn test_app_release(value: Option<std::ffi::OsString>) -> Option<String> {
    if cfg!(feature = "harness") { value.and_then(|v| v.into_string().ok()).filter(|v| !v.is_empty()) } else { None }
}

impl Workspace {
    /// Why `m` can't be updated from here, if it can't:
    /// another machine needs an SSH address, and to be this home's own.
    pub fn can_update(&self, m: &MachineView) -> Result<(), String> {
        if &m.id == self.machines.local_id() {
            return Ok(());
        }
        if m.kind != Kind::Owner {
            return Err(format!("{} only shares sessions with this home: its owner updates it", m.name));
        }
        if self.asks_daemon(m) || m.ssh.is_some() {
            return Ok(());
        }
        Err(if m.update_feature {
            format!("{} isn't reached now, and has no SSH address to update it over", m.name)
        } else {
            format!("{}'s yori is too old to be asked to update: give it an SSH address to update it once", m.name)
        })
    }

    /// Whether `m`'s own daemon can be asked to update it now: it says it can,
    /// and it is reached.
    fn asks_daemon(&self, m: &MachineView) -> bool {
        m.update_feature && matches!(m.reach, Reach::Local | Reach::Online { .. })
    }

    /// How `m`'s version compares with this app's: its own version, or in a
    /// harness build the release it is tested with ([`test_app_release`]).
    /// Only this comparison takes that release: whether the app is a
    /// release, and every version it shows, stay its own.
    pub fn compared(&self, m: &MachineView) -> Compared {
        Compared::of(Some(self.compared_as()), m.version.as_deref())
    }

    /// What this app compares its machines with: its own version, or the
    /// release a harness build is tested with.
    pub fn compared_as(&self) -> &str {
        self.machine_settings.compared_as.as_deref().unwrap_or(app_version())
    }

    /// Whether `m` can be updated to match this app now: the sidebar's Update,
    /// and the card's "Update to match this app". Its version differs; another
    /// machine needs an SSH address and to be this home's own; this machine,
    /// this app to be a release (a local build has none to fetch).
    pub fn offers_match(&self, m: &MachineView) -> bool {
        let this = &m.id == self.machines.local_id();
        !matches!(self.compared(m), Compared::Same | Compared::Unknown)
            && self.can_update(m).is_ok()
            && !self.updating(&m.id)
            && (!this || yori_version::Version::parse(app_version()).released)
    }

    /// Whether `m` is being updated now.
    pub fn updating(&self, m: &MachineId) -> bool {
        self.machine_settings.cards.get(m).is_some_and(|c| c.updating.is_some())
    }

    /// "Update to match this Mac" or "Update to a version…" done: the update
    /// runs in a terminal of its own, in a new session on this machine (its tab
    /// behind the settings tab, as Add a machine's SSH run), and the card says
    /// how it went once it ends.
    ///
    /// - matching another machine: `yori connect <ssh> [--port <p>]
    ///   --yes`, which installs this machine's release there (or, for a
    ///   local build, the static build `just server-builds` made of it);
    /// - a version for another machine: `ssh [-p <p>] -- <ssh>
    ///   .local/bin/yori update [<version>]`;
    /// - a version for this machine: `yori update [<version>]`.
    pub fn update_machine(&mut self, machine: &MachineId, update: Update) -> Result<(), String> {
        self.uncopy();
        let m = self.machines.get(machine).ok_or("that machine is no longer dialed")?.clone();
        let fail = |w: &mut Self, why: String| -> Result<(), String> {
            w.machine_settings.card(machine).update = Said::refused(why.clone());
            Err(why)
        };
        if let Err(why) = self.can_update(&m) {
            return fail(self, why);
        }
        if self.machine_settings.cards.get(machine).is_some_and(|c| c.updating.is_some()) {
            return fail(self, format!("{} is being updated already", m.name));
        }
        let this = &m.id == self.machines.local_id();
        if let Update::To(Some(v)) = &update
            && let Some(why) = version_problem(v)
        {
            return fail(self, why);
        }
        // Through its own daemon: no
        // tab, no SSH. Matching this app asks for the app's release; a
        // local build has none, and goes over SSH as before.
        let app = yori_version::Version::parse(app_version());
        let asked = match &update {
            Update::To(v) => Some(v.as_deref().map(|v| v.trim().trim_start_matches('v').to_string())),
            Update::Match if app.released => Some(Some(app.release.to_string())),
            Update::Match => None,
        };
        if let Some(version) = asked.filter(|_| self.asks_daemon(&m)) {
            let doing = format!("Updating to {}…", version.as_deref().map_or("the latest release", |v| v));
            self.effects.push(Effect::UpdateMachine { machine: machine.clone(), version });
            let card = self.machine_settings.card(machine);
            card.updating = Some(Updating::Daemon);
            card.update = Some(Said { text: doing, refused: false });
            return Ok(());
        }
        let yori = self.connect.yori.as_ref().map_or_else(|| "yori".to_string(), |p| p.display().to_string());
        let (argv, doing) = match (&update, this) {
            (Update::Match, true) => {
                let app = yori_version::Version::parse(app_version());
                if !app.released {
                    let why =
                        "this app is a local build, with no release to fetch: `just install` updates this machine";
                    return fail(self, why.into());
                }
                (vec![yori, "update".into(), app.release.to_string()], format!("Updating to {}…", app.release))
            }
            (Update::To(Some(v)), _) if version_problem(v).is_some() => {
                return fail(self, version_problem(v).unwrap_or_default());
            }
            (Update::Match, false) => {
                let ssh = m.ssh.clone().unwrap_or_else(|| SshAddress { address: String::new(), port: None });
                let mut argv = vec![yori, "connect".into(), ssh.address];
                if let Some(p) = ssh.port {
                    argv.extend(["--port".into(), p.to_string()]);
                }
                argv.push("--yes".into());
                (argv, "Updating to match this app…".to_string())
            }
            (Update::To(v), true) => {
                let mut argv = vec![yori, "update".into()];
                argv.extend(v.iter().map(|v| v.trim().trim_start_matches('v').to_string()));
                (argv, format!("Updating to {}…", v.as_deref().map_or("the latest release", str::trim)))
            }
            (Update::To(v), false) => {
                let ssh = m.ssh.clone().unwrap_or_else(|| SshAddress { address: String::new(), port: None });
                let mut argv = vec!["ssh".to_string()];
                if let Some(p) = ssh.port {
                    argv.extend(["-p".into(), p.to_string()]);
                }
                argv.extend(["--".into(), ssh.address, ".local/bin/yori".into(), "update".into()]);
                argv.extend(v.iter().map(|v| v.trim().trim_start_matches('v').to_string()));
                (argv, format!("Updating to {}…", v.as_deref().map_or("the latest release", str::trim)))
            }
        };
        let local = self.machines.local_id().clone();
        let folder = self.home.clone();
        match self.start_session(local, folder, Run::Command(argv), false) {
            Ok(pane) => {
                let card = self.machine_settings.card(machine);
                card.updating = Some(Updating::Tab(pane));
                card.update = Some(Said { text: doing, refused: false });
                Ok(())
            }
            Err(why) => fail(self, format!("couldn't start the update: {why}")),
        }
    }

    /// An update's terminal ended (or its tab closed): its card says how
    /// it went, every machine's version is read again, and a tab that
    /// ended well closes (one that failed stays, to read).
    pub(in super::super) fn update_heard(&mut self, pane: crate::model::layout::PaneId) {
        use crate::model::pane::Status;
        let Some(machine) = self
            .machine_settings
            .cards
            .iter()
            .find(|(_, c)| c.updating == Some(Updating::Tab(pane)))
            .map(|(m, _)| m.clone())
        else {
            return;
        };
        let ended = match self.panes.get(&pane).map(|p| &p.status) {
            None => Some(Err("its tab was closed before it ended".to_string())),
            Some(Status::Exited(Some(0))) => Some(Ok(())),
            Some(Status::Exited(code)) => Some(Err(match code {
                Some(c) => format!("the update failed (exit {c}): its tab says why"),
                None => "the update failed: its tab says why".into(),
            })),
            Some(Status::Failed(why)) => Some(Err(format!("the update didn't start: {why}"))),
            Some(Status::Lost | Status::LostKept | Status::EndedWhileClosed | Status::Detached(_)) => {
                Some(Err("its terminal ended".into()))
            }
            _ => None,
        };
        let Some(ended) = ended else { return };
        self.update_ended(&machine, ended.clone().map(|()| None));
        if ended.is_ok() && self.panes.contains_key(&pane) {
            let _ = self.close_pane(pane);
        }
    }

    /// How an update asked of a machine's daemon ended: the version it
    /// runs now (`0.2.0+a1b2c3d`), or why not.
    pub fn on_updated(&mut self, machine: &MachineId, result: Result<String, String>) {
        if !self.machine_settings.cards.get(machine).is_some_and(|c| c.updating == Some(Updating::Daemon)) {
            return;
        }
        if let (Ok(version), Some(m)) = (&result, self.machines.get_mut(machine)) {
            m.version = Some(version.clone());
        }
        self.update_ended(machine, result.map(Some));
    }

    /// An update of `machine` ended: its card says so (with the version it
    /// runs now, when known), and "Update all" hears of it.
    fn update_ended(&mut self, machine: &MachineId, ended: Result<Option<String>, String>) {
        let card = self.machine_settings.card(machine);
        card.updating = None;
        card.update = match &ended {
            Ok(Some(v)) => Said::done(&format!("Updated to {}", version_shown(v))),
            Ok(None) => Said::done("Updated"),
            Err(why) => Said::refused(why.clone()),
        };
        self.effects.push(Effect::ReadVersions);
        self.update_all_heard(machine, &ended);
    }

    /// `machine.update <machine> [<version>]` (the latest with none), and
    /// `machine.match <machine>`: what a card's buttons do.
    pub(in super::super) fn update_command(&mut self, args: &[String], matching: bool) -> Result<(), String> {
        let name = if matching { "machine.match" } else { "machine.update" };
        let [who, rest @ ..] = args else { return Err(format!("which machine? `{name}` needs it")) };
        let id = self.machines.find(who)?.id.clone();
        let update = if matching { Update::Match } else { Update::To(rest.first().cloned()) };
        self.update_machine(&id, update)
    }

    /// A machine's version, as its daemon says it.
    pub fn on_version(&mut self, machine: &MachineId, version: String) {
        if let Some(m) = self.machines.get_mut(machine) {
            m.version = Some(version);
        }
    }
}

#[cfg(test)]
mod tests;
