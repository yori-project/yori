//! Updating a machine from its card: what an update asks, the
//! versions compared, whether the card offers one, the update run and what it
//! came to.

use super::super::{Effect, Workspace};
use super::CardLine;
use crate::language::Languages;
use crate::language::Said;
use crate::model::machines::{Kind, MachineId, MachineView, Reach};
use crate::model::run::Run;
use std::time::SystemTime;
use yori_client::{Build, FilesNotRead, SshAddress};

/// The most a card's version field holds, in characters.
pub const MAX_VERSION_TYPED: usize = 32;

/// What an update asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    /// The same version as this app: its release, asked of the machine's
    /// daemon; over SSH, `yori connect` again, which installs this
    /// machine's release (or its local build).
    Match,
    /// A release, the latest if none: asked of the machine's daemon; over
    /// SSH, `yori update [<version>]` there.
    To(Option<String>),
}

/// How an update under way runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Updating {
    /// Asked of the machine's own daemon (`Update`): no tab.
    Daemon,
    /// In a terminal of its own on this machine, over SSH: another machine
    /// not reached now, or matched to this app's local build.
    Tab(crate::model::layout::PaneId),
}

/// How a machine's daemon build compares with this app's version: by
/// release alone. The app and `yori` are built from two repositories, so
/// their commits never match and say nothing of each other; a card shows
/// the daemon's commit and whether it is a local build, never compares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compared {
    /// Not known yet (it hasn't been reached, or doesn't say).
    Unknown,
    /// The same release, whatever either was built from.
    Same,
    /// An older release than this app's.
    Behind,
    /// A newer release than this app's.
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

    /// Compare a daemon's build, `theirs`, with `this` app's version
    /// (`0.2.0+a1b2c3d`), by release alone.
    pub fn of(this: &str, theirs: Option<&Build>) -> Compared {
        let Some(theirs) = theirs else { return Compared::Unknown };
        let this = yori_version::Version::parse(this).release;
        if this == theirs.release {
            Compared::Same
        } else if yori_proto::release::is_newer(this, &theirs.release) {
            Compared::Behind
        } else {
            Compared::Different
        }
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
    pub fn can_update(&self, m: &MachineView) -> Result<(), Said> {
        if &m.id == self.machines.local_id() {
            return Ok(());
        }
        if m.kind != Kind::Owner {
            return Err(format!("{} only shares sessions with this home: its owner updates it", m.name).into());
        }
        if self.asks_daemon(m) || m.ssh.is_some() {
            return Ok(());
        }
        Err(format!("{} isn't reached now, and has no SSH address to update it over", m.name).into())
    }

    /// Whether `m`'s own daemon can be asked to update it now: it is
    /// reached.
    fn asks_daemon(&self, m: &MachineView) -> bool {
        matches!(m.reach, Reach::Local | Reach::Online { .. })
    }

    /// How `m`'s version compares with this app's: its own version, or in a
    /// harness build the release it is tested with ([`test_app_release`]).
    /// Only this comparison takes that release: whether the app is a
    /// release, and every version it shows, stay its own.
    pub fn compared(&self, m: &MachineView) -> Compared {
        Compared::of(self.compared_as(), m.build())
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

    /// "Update to match this Mac" or "Update to a version…" done: asked of
    /// the machine's own daemon when it is reached and there is a release
    /// to ask for; otherwise the update runs over SSH in a terminal of its
    /// own, in a new session on this machine (its tab behind the settings
    /// tab, as Add a machine's SSH run), and the card says how it went once
    /// it ends.
    ///
    /// - matching another machine: `yori connect <ssh> [--port <p>]
    ///   --yes`, which installs this machine's release there (or, for a
    ///   local build, the static build `just server-builds` made of it);
    /// - a version for another machine: `ssh [-p <p>] -- <ssh>
    ///   .local/bin/yori update [<version>]`.
    pub fn update_machine(&mut self, machine: &MachineId, update: Update) -> Result<(), Said> {
        self.uncopy();
        let m = self.machines.get(machine).ok_or("that machine is no longer dialed")?.clone();
        let fail = |w: &mut Self, why: Said| -> Result<(), Said> {
            w.machine_settings.card(machine).update = CardLine::refused(why.clone());
            Err(why)
        };
        if let Err(why) = self.can_update(&m) {
            return fail(self, why);
        }
        if self.machine_settings.cards.get(machine).is_some_and(|c| c.updating.is_some()) {
            return fail(self, format!("{} is being updated already", m.name).into());
        }
        let this = &m.id == self.machines.local_id();
        if let Update::To(Some(v)) = &update
            && let Some(why) = version_problem(v)
        {
            return fail(self, why.into());
        }
        // Through its own daemon: no tab, no SSH. Matching this app asks
        // for the app's release; a local build has none, so matching it
        // goes over SSH.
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
            card.update = Some(CardLine { text: doing.into(), refused: false });
            return Ok(());
        }
        // This machine's daemon is always asked: only matching a local
        // build, with no release to ask for, comes this far.
        if this {
            let why = "this app is a local build, with no release to fetch: `just install` updates this machine";
            return fail(self, why.into());
        }
        let yori = self.connect.yori.as_ref().map_or_else(|| "yori".to_string(), |p| p.display().to_string());
        let (argv, doing) = match &update {
            Update::To(Some(v)) if version_problem(v).is_some() => {
                return fail(self, version_problem(v).unwrap_or_default().into());
            }
            Update::Match => {
                let ssh = m.ssh.clone().unwrap_or_else(|| SshAddress { address: String::new(), port: None });
                let mut argv = vec![yori, "connect".into(), ssh.address];
                if let Some(p) = ssh.port {
                    argv.extend(["--port".into(), p.to_string()]);
                }
                argv.push("--yes".into());
                (argv, "Updating to match this app…".to_string())
            }
            Update::To(v) => {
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
                card.update = Some(CardLine { text: doing.into(), refused: false });
                Ok(())
            }
            Err(why) => fail(self, format!("couldn't start the update: {}", Languages::english(&why)).into()),
        }
    }

    /// An update's terminal ended (or its tab closed): its card says how
    /// it went, and a tab that ended well closes (one that failed stays,
    /// to read).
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
            Some(Status::Failed(why)) => Some(Err(format!("the update didn't start: {}", Languages::english(why)))),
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
    /// runs now (`0.2.0+a1b2c3d`), or why not. Its card shows the build its
    /// daemon's welcome says, never the update's report.
    pub fn on_updated(&mut self, machine: &MachineId, result: Result<String, String>) {
        if !self.machine_settings.cards.get(machine).is_some_and(|c| c.updating == Some(Updating::Daemon)) {
            return;
        }
        self.update_ended(machine, result.map(Some));
    }

    /// An update of `machine` ended: its card says so (with the version it
    /// runs now, when known), and "Update all" hears of it. Its build is
    /// left to its daemon, whose new connection's welcome says the new one,
    /// before or after this.
    fn update_ended(&mut self, machine: &MachineId, ended: Result<Option<String>, String>) {
        let card = self.machine_settings.card(machine);
        card.updating = None;
        card.update = match &ended {
            Ok(Some(v)) => CardLine::done(format!("Updated to {}", version_shown(v))),
            Ok(None) => CardLine::done("Updated"),
            Err(why) => CardLine::refused(why.clone()),
        };
        self.update_all_heard(machine, &ended);
    }

    /// `machine.update <machine> [<version>]` (the latest with none), and
    /// `machine.match <machine>`: what a card's buttons do.
    pub(in super::super) fn update_command(&mut self, args: &[String], matching: bool) -> Result<(), Said> {
        let name = if matching { "machine.match" } else { "machine.update" };
        let [who, rest @ ..] = args else { return Err(format!("which machine? `{name}` needs it").into()) };
        let id = self.machines.find(who)?.id.clone();
        let update = if matching { Update::Match } else { Update::To(rest.first().cloned()) };
        self.update_machine(&id, update)
    }

    /// What `machine`'s client is told at `at` of the files its daemon
    /// didn't read (`None`: not told).
    pub fn on_files_not_read(&mut self, machine: &MachineId, told: Option<FilesNotRead>, at: SystemTime) {
        if let Some(m) = self.machines.get_mut(machine) {
            m.files_not_read.told(told, at);
        }
    }

    /// `machine`'s build, as its client is told it at `at` (`None`: not
    /// told: no connection, or one whose welcome says none).
    pub fn on_build(&mut self, machine: &MachineId, build: Option<Build>, at: SystemTime) {
        if let Some(m) = self.machines.get_mut(machine) {
            m.build_told.told(build, at);
        }
    }
}

#[cfg(test)]
mod tests;
