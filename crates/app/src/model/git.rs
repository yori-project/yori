//! When the pane bar's branch and diff are read again,
//! and what each read found: for shown panes only, one read per
//! repository at a time, never on a timer while nothing happens.
//!
//! A read is asked for when a pane attaches, when its folder changes, when
//! the window gains focus, after the app itself changes the repository
//! (its switch, stage and commit), and once a pane's output has been
//! quiet for [`QUIET`] after some output, at most once every [`EVERY`] per
//! repository. At most [`IN_FLIGHT`] reads run on a machine at once; more
//! wait, oldest first, at most [`WAITING`] of them. Each is an exec on the
//! terminal's machine that its daemon ends after 10 s; a read that fails
//! keeps the fields as they were. Whether a machine has git is checked
//! once, before its first read, and again each time the window gains focus.
//!
//! The model never runs anything: it says what to read as [`Ask`]s, and
//! hears what came back through [`Git::on_read`] and [`Git::on_check`].

use super::machines::MachineId;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use yori_client::GitRead;
use yori_client::git::Status;

/// How long a pane's output must have been quiet, after some, before its
/// repository is read again.
pub const QUIET: Duration = Duration::from_secs(2);
/// The least time between two reads of a repository asked for by output.
pub const EVERY: Duration = Duration::from_secs(5);
/// The most reads running on one machine at once.
pub const IN_FLIGHT: usize = 4;
/// The most reads waiting on one machine; past it, a new one isn't queued
/// (its fields keep what they had until the next reason to read).
pub const WAITING: usize = 64;

/// Why a read is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The pane attached, was first shown since it changed, or its folder changed.
    Shown,
    /// The window gained focus.
    Focus,
    /// The app itself changed the repository.
    Changed,
    /// The pane's output has been quiet for [`QUIET`] after some.
    Quiet,
}

/// What the model asks the client crate to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Check whether `machine` has git.
    Check(MachineId),
    /// Read git in `folder` on `machine`.
    Read(MachineId, PathBuf),
}

/// Whether a machine has git, as far as is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Presence {
    /// Not checked yet (or checked again: the window gained focus).
    #[default]
    Unknown,
    /// Being checked.
    Checking,
    /// It has.
    Present,
    /// It hasn't: nothing is read there, and no branch or diff shows.
    Absent,
}

/// One folder a pane is in.
#[derive(Debug, Clone, Default)]
struct Folder {
    /// Its repository's top folder, once a read has said (`Some(None)`:
    /// it isn't in one).
    root: Option<Option<PathBuf>>,
}

/// One repository.
#[derive(Debug, Clone)]
struct Repo {
    /// What the last read that worked found.
    status: Option<Status>,
    /// When it was last asked for.
    asked: Option<Instant>,
    /// A read asked by output waits until this ([`EVERY`] after the last).
    due: Option<Instant>,
}

/// One machine's reads.
#[derive(Debug, Clone, Default)]
struct Machine {
    presence: Presence,
    /// Folders being read.
    reading: Vec<PathBuf>,
    /// Folders waiting to be read, oldest first.
    waiting: VecDeque<PathBuf>,
    /// Folders read again once their read in flight is back (asked for
    /// meanwhile).
    again: Vec<PathBuf>,
    folders: HashMap<PathBuf, Folder>,
    repos: HashMap<PathBuf, Repo>,
}

impl Machine {
    /// `folder`'s repository's top folder, once a read has said it is in one.
    fn root_of(&self, folder: &Path) -> Option<PathBuf> {
        self.folders.get(folder).and_then(|f| f.root.clone()).flatten()
    }

    /// Whether a read of `root`'s repository asked for by output, at `now`,
    /// waits: output asks at most once every 5 s per repository.
    fn hold_back(&mut self, root: Option<&PathBuf>, now: Instant) -> bool {
        if let Some(root) = root
            && let Some(repo) = self.repos.get_mut(root)
            && let Some(asked) = repo.asked
            && now < asked + EVERY
        {
            repo.due = Some(asked + EVERY);
            return true;
        }
        false
    }

    /// Queue a read of `folder` (in `root`'s repository, if known) at
    /// `now`: whether it was queued. One read per repository at a time:
    /// another folder of it being read (or waiting) does for this one, once
    /// it has been read itself.
    fn queue(&mut self, folder: &Path, root: Option<&PathBuf>, now: Instant) -> bool {
        let same = |f: &PathBuf| f == folder || (root.is_some() && self.root_of(f).as_ref() == root);
        if self.reading.iter().any(&same) {
            if !self.again.iter().any(|f| f == folder) {
                self.again.push(folder.to_path_buf());
            }
            return false;
        }
        if self.waiting.iter().any(&same) {
            return false;
        }
        if self.waiting.len() >= WAITING {
            return false;
        }
        if let Some(root) = root
            && let Some(repo) = self.repos.get_mut(root)
        {
            repo.asked = Some(now);
            repo.due = None;
        }
        self.waiting.push_back(folder.to_path_buf());
        true
    }
}

/// Every machine's git reads.
#[derive(Debug, Clone, Default)]
pub struct Git {
    machines: HashMap<MachineId, Machine>,
    asks: Vec<Ask>,
}

impl Git {
    /// What `folder` on `machine` shows: its repository's last read, or
    /// `None` (not a repository, no git there, or not read yet).
    pub fn status(&self, machine: &MachineId, folder: &Path) -> Option<&Status> {
        let m = self.machines.get(machine)?;
        if m.presence == Presence::Absent {
            return None;
        }
        let root = m.folders.get(folder)?.root.as_ref()?.as_ref()?;
        m.repos.get(root)?.status.as_ref()
    }

    /// Whether `machine` is known to have no git.
    pub fn no_git(&self, machine: &MachineId) -> bool {
        self.machines.get(machine).is_some_and(|m| m.presence == Presence::Absent)
    }

    /// How many answers are still to come: checks and reads asked for and
    /// not back yet, and reads waiting their turn behind them.
    pub fn pending(&self) -> usize {
        self.machines
            .values()
            .map(|m| usize::from(m.presence == Presence::Checking) + m.reading.len() + m.waiting.len())
            .sum()
    }

    /// Ask for `folder` on `machine` to be read, for `why`, at `now`.
    pub fn want(&mut self, machine: &MachineId, folder: &Path, why: Why, now: Instant) {
        if !self.check_for_git(machine) {
            return;
        }
        let m = self.machines.get_mut(machine).expect("just made");
        let root = m.root_of(folder);
        if why == Why::Quiet && m.hold_back(root.as_ref(), now) {
            return;
        }
        if m.queue(folder, root.as_ref(), now) {
            self.pump(machine);
        }
    }

    /// Whether `machine` may have git: not known to have none. Not checked
    /// yet, it is checked first.
    fn check_for_git(&mut self, machine: &MachineId) -> bool {
        let m = self.machines.entry(machine.clone()).or_default();
        match m.presence {
            Presence::Absent => return false,
            Presence::Unknown => {
                m.presence = Presence::Checking;
                self.asks.push(Ask::Check(machine.clone()));
            }
            Presence::Checking | Presence::Present => {}
        }
        true
    }

    /// The window gained focus: whether each machine has git is checked
    /// again before its next read.
    pub fn on_focus(&mut self) {
        for m in self.machines.values_mut() {
            if matches!(m.presence, Presence::Present | Presence::Absent) {
                m.presence = Presence::Unknown;
            }
        }
    }

    /// Reads asked for by output that were held back by [`EVERY`] and are
    /// due by `now`: asked for again. When the next one falls due, if any.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut due = Vec::new();
        for (id, m) in &mut self.machines {
            for (root, repo) in &mut m.repos {
                if repo.due.is_some_and(|d| d <= now) {
                    repo.due = None;
                    // Any folder of it.
                    if let Some(folder) = m
                        .folders
                        .iter()
                        .find(|(_, f)| f.root.as_ref().and_then(|r| r.as_ref()) == Some(root))
                        .map(|(f, _)| f.clone())
                    {
                        due.push((id.clone(), folder));
                    }
                }
            }
        }
        for (machine, folder) in due {
            self.want(&machine, &folder, Why::Changed, now);
        }
        self.machines.values().flat_map(|m| m.repos.values().filter_map(|r| r.due)).min()
    }

    /// Whether `machine` has git, as its check said (`Err`: it couldn't be
    /// checked, so it is checked again before the next read).
    pub fn on_check(&mut self, machine: &MachineId, result: Result<bool, String>) {
        let Some(m) = self.machines.get_mut(machine) else { return };
        match result {
            Ok(true) => {
                m.presence = Presence::Present;
                self.pump(machine);
            }
            Ok(false) => {
                m.presence = Presence::Absent;
                m.waiting.clear();
                m.again.clear();
                m.repos.clear();
                m.folders.clear();
            }
            Err(_) => {
                m.presence = Presence::Unknown;
                m.waiting.clear();
            }
        }
    }

    /// A read of `folder` on `machine` came back. Whether anything shown changed.
    pub fn on_read(
        &mut self,
        machine: &MachineId,
        folder: &Path,
        result: Result<GitRead, String>,
        now: Instant,
    ) -> bool {
        let Some(m) = self.machines.get_mut(machine) else { return false };
        m.reading.retain(|f| f != folder);
        let changed = match result {
            Ok(GitRead::Repository(status)) => {
                let root = status.root.clone();
                let f = m.folders.entry(folder.to_path_buf()).or_default();
                let was = f.root.clone();
                f.root = Some(Some(root.clone()));
                let repo = m.repos.entry(root.clone()).or_insert(Repo { status: None, asked: Some(now), due: None });
                let changed = repo.status.as_ref() != Some(&status) || was != Some(Some(root));
                repo.status = Some(status);
                changed
            }
            Ok(GitRead::NotARepository) => {
                let f = m.folders.entry(folder.to_path_buf()).or_default();
                let changed = f.root.as_ref().is_none_or(|r| r.is_some());
                f.root = Some(None);
                changed
            }
            Ok(GitRead::NoGit) => {
                self.on_check(machine, Ok(false));
                return true;
            }
            // Its fields keep what they had.
            Err(_) => false,
        };
        let m = self.machines.get_mut(machine).expect("found above");
        if let Some(i) = m.again.iter().position(|f| f == folder) {
            m.again.remove(i);
            if !m.waiting.iter().any(|f| f == folder) {
                m.waiting.push_back(folder.to_path_buf());
            }
        }
        self.pump(machine);
        changed
    }

    /// Forget what's known of `machine` (it was forgotten).
    pub fn forget(&mut self, machine: &MachineId) {
        self.machines.remove(machine);
    }

    /// Take what to ask for now.
    pub fn take_asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    /// Start waiting reads on `machine`, up to [`IN_FLIGHT`], once it is
    /// known to have git.
    fn pump(&mut self, machine: &MachineId) {
        let Some(m) = self.machines.get_mut(machine) else { return };
        if m.presence != Presence::Present {
            return;
        }
        while m.reading.len() < IN_FLIGHT {
            let Some(folder) = m.waiting.pop_front() else { break };
            m.reading.push(folder.clone());
            self.asks.push(Ask::Read(machine.clone(), folder));
        }
    }
}

#[cfg(test)]
mod tests;
