//! The config folder: `settings.toml`, `keys.toml`, `snippets.toml`,
//! `actions.toml`, `themes/` and `icons/actions/`, read, watched and written
//! on a thread of its own, so the window never waits on the disk.
//!
//! - **Reading** is bounded: each file at most [`MAX_FILE`], at most
//!   [`MAX_THEMES`] theme files. What a file sets applies; a bad value is
//!   reported with its line and keeps what applied before; a file that
//!   isn't TOML (half written, say) changes nothing and is reported.
//! - **Watching** costs nothing while nothing changes: the thread sleeps
//!   in the OS's file notifications (inotify on Linux, kqueue on macOS)
//!   and wakes only when something in the folder changes, then reads it
//!   all again once things have settled ([`SETTLE`]). The window also
//!   asks for a read when it gains focus, a backstop where the OS can't
//!   say (a file reached through a link elsewhere).
//! - **Writing** (the settings tab) edits the person's own text, read
//!   afresh, changing only the one line ([`settings::edit`]) or snippet
//!   ([`crate::model::snippets::apply`]) or quick action
//!   ([`crate::model::quick_actions::apply`]); refuses a
//!   file it can't read rather than write over it; and writes a new file
//!   beside it, flushed, then renamed over it (through a link, to the
//!   file it points at), so the file is always whole. The window hears
//!   "saved" only after that.

use crate::model::Problem;
use crate::model::keymap::{Keymap, Platform};
use crate::model::quick_actions::icon_file::{self, ActionIcon};
use crate::model::quick_actions::{self as actions, QuickActions};
use crate::model::settings::{self, Settings};
use crate::model::snippets::{Change, Snippet};
use crate::model::theme::Theme;
use crate::paths::Paths;
use confirming::{CONFIRM_AFTER, Confirming};
use files::{NewFile, links_to_nothing, read, write_atomic};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The largest config file read (a settings file is a few hundred bytes).
pub const MAX_FILE: u64 = 1 << 20;
/// The most theme files listed.
pub const MAX_THEMES: usize = 64;
/// The longest theme name shown, in characters.
pub const MAX_THEME_NAME: usize = 64;
/// How long changes must stop before the folder is read again.
pub const SETTLE: Duration = Duration::from_millis(40);
/// The most writes waiting for the thread.
const QUEUE: usize = 16;

/// A theme file in `themes/`.
#[derive(Debug, Clone, PartialEq)]
pub struct UserTheme {
    /// Its file name without `.toml`: what `theme` names it by.
    pub id: String,
    /// The theme, over Yori Dark.
    pub theme: Theme,
    /// What couldn't apply in it.
    pub problems: Vec<Problem>,
}

/// Everything in the config folder, read.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// The settings that apply.
    pub settings: Settings,
    /// The keys.
    pub keymap: Keymap,
    /// The person's themes, by file name.
    pub themes: Vec<UserTheme>,
    /// The snippets, in their file's order.
    pub snippets: Vec<Snippet>,
    /// The quick actions, and what each surface shows.
    pub quick_actions: QuickActions,
    /// The person's icons for them, by file name.
    pub action_icons: Vec<ActionIcon>,
    /// What's wrong in the files, each with its file and line.
    pub problems: Vec<String>,
}

/// What the thread tells the window.
pub enum Notice {
    /// The folder, read again (it changed, or was written).
    Loaded(Box<Loaded>),
    /// A write: the id [`Config::set`] gave it, and whether it was done
    /// (or why not: then nothing changed).
    Saved {
        /// Which write.
        id: u64,
        /// How it went.
        result: Result<(), String>,
    },
    /// The change to the snippets asked of [`Config::change_snippets`]: done,
    /// or why not (then nothing changed). After the [`Notice::Loaded`] that
    /// shows it.
    SnippetsChanged(Result<(), String>),
    /// The change to the quick actions asked of
    /// [`Config::change_quick_actions`], likewise.
    QuickActionsChanged(Result<(), String>),
    /// The icon asked of [`Config::add_icon`]: its file's name in
    /// `icons/actions/`, or why it was refused. After the
    /// [`Notice::Loaded`] that has it.
    IconAdded(Result<String, String>),
}

/// What applied before the folder is read: what a file that can't be read
/// now goes on saying.
#[derive(Debug, Clone, Default)]
pub struct Last {
    /// The settings.
    pub settings: Settings,
    /// The snippets.
    pub snippets: Vec<Snippet>,
    /// The quick actions and their places.
    pub quick_actions: QuickActions,
    /// Their icons: one whose file hasn't changed isn't decoded again.
    pub action_icons: Vec<ActionIcon>,
}

impl Last {
    /// What `loaded` says.
    pub fn of(loaded: &Loaded) -> Last {
        Last {
            settings: loaded.settings.clone(),
            snippets: loaded.snippets.clone(),
            quick_actions: loaded.quick_actions.clone(),
            action_icons: loaded.action_icons.clone(),
        }
    }
}

enum Request {
    Snippets(Change),
    QuickActions(actions::Change),
    AddIcon(PathBuf),
    Set { id: u64, key: String, value: toml::Value },
    Reload,
}

/// The config thread. Dropping it stops the thread.
pub struct Config {
    requests: mpsc::SyncSender<Request>,
    /// The id the next write gets.
    next: std::cell::Cell<u64>,
    waker: Waker,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// Read the folder now (at launch, before the window opens), over `last`.
pub fn load(paths: &Paths, platform: Platform, last: &Last) -> Loaded {
    let mut problems = Vec::new();
    let settings = match read(&paths.config.join("settings.toml")) {
        Ok(Some(text)) => {
            let (settings, p, _) = Settings::parse_over(&text, &last.settings);
            problems.extend(p.into_iter().map(|p| format!("settings.toml {p}")));
            settings
        }
        Ok(None) if links_to_nothing(&paths.config.join("settings.toml")) => {
            problems.push("settings.toml: it links to a file that isn't there".into());
            Settings::default().of_an_unread_file()
        }
        Ok(None) => Settings::default(),
        Err(why) => {
            problems.push(format!("settings.toml: {why}"));
            last.settings.of_an_unread_file()
        }
    };
    let mut keymap = Keymap::defaults(platform);
    match read(&paths.config.join("keys.toml")) {
        Ok(Some(text)) => problems.extend(keymap.apply(&text).into_iter().map(|p| format!("keys.toml {p}"))),
        Ok(None) => {}
        Err(why) => problems.push(format!("keys.toml: {why}")),
    }
    let snippets = snippets::load(&paths.config, &last.snippets, &mut problems);
    let action_icons = action_icons::load(&paths.config, &last.action_icons, &mut problems);
    let quick_actions = quick_actions::load(&paths.config, &last.quick_actions, &mut problems);
    let themes = themes::load(&paths.config.join("themes"), &mut problems);
    Loaded { settings, keymap, themes, snippets, quick_actions, action_icons, problems }
}

impl Config {
    /// Start the thread: it watches the folder and tells `notify` what it
    /// reads, starting from `last` (what the launch read).
    pub fn start(
        paths: Paths,
        platform: Platform,
        last: Last,
        notify: impl Fn(Notice) + Send + 'static,
    ) -> std::io::Result<Config> {
        Config::confirming_after(CONFIRM_AFTER, paths, platform, last, notify)
    }

    /// [`Config::start`], with the time until what `settings.toml` leaves
    /// out of usage reports is confirmed.
    fn confirming_after(
        confirm_after: Duration,
        paths: Paths,
        platform: Platform,
        last: Last,
        notify: impl Fn(Notice) + Send + 'static,
    ) -> std::io::Result<Config> {
        // The folders exist, so they can be watched (and written to later).
        for folder in ["themes", icon_file::FOLDER] {
            let _ = std::fs::create_dir_all(paths.config.join(folder));
        }
        let (requests, rx) = mpsc::sync_channel(QUEUE);
        let watcher = watch::Watcher::new(&paths.config)?;
        let waker = watcher.waker();
        let thread = std::thread::Builder::new().name("yori-app-config".into()).spawn(move || {
            let confirming = Confirming::new(confirm_after);
            Follower { paths, platform, last, watcher, confirming, notify }.run(&rx);
        })?;
        Ok(Config { requests, next: std::cell::Cell::new(1), waker, thread: Some(thread) })
    }

    /// Write `key = value` into `settings.toml`; [`Notice::Saved`] with
    /// the id returned says how it went. Refused at once only when too many
    /// writes are waiting.
    pub fn set(&self, key: &str, value: toml::Value) -> Result<u64, String> {
        let id = self.next.get();
        self.ask(Request::Set { id, key: key.into(), value })?;
        self.next.set(id + 1);
        Ok(id)
    }

    /// Make `change` in `snippets.toml`; [`Notice::SnippetsChanged`] says
    /// how it went. Refused at once only when too many writes are waiting.
    pub fn change_snippets(&self, change: Change) -> Result<(), String> {
        self.ask(Request::Snippets(change))
    }

    /// Make `change` in `actions.toml`; [`Notice::QuickActionsChanged`] says
    /// how it went. Refused at once as [`Config::change_snippets`] is.
    pub fn change_quick_actions(&self, change: actions::Change) -> Result<(), String> {
        self.ask(Request::QuickActions(change))
    }

    /// Copy the picture at `path` into `icons/actions/`, never over one
    /// there; [`Notice::IconAdded`] says how it went. Refused at once as
    /// [`Config::change_snippets`] is.
    pub fn add_icon(&self, path: PathBuf) -> Result<(), String> {
        self.ask(Request::AddIcon(path))
    }

    fn ask(&self, request: Request) -> Result<(), String> {
        self.requests.try_send(request).map_err(|_| "too many changes are waiting to be saved".to_string())?;
        self.waker.wake();
        Ok(())
    }

    /// Read the folder again (the window gained focus).
    pub fn reload(&self) {
        if self.requests.try_send(Request::Reload).is_ok() {
            self.waker.wake();
        }
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        self.waker.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The config thread's own.
struct Follower<N> {
    paths: Paths,
    platform: Platform,
    /// What was last read.
    last: Last,
    watcher: watch::Watcher,
    confirming: Confirming,
    notify: N,
}

impl<N: Fn(Notice)> Follower<N> {
    /// Read the folder whenever it changes and do what is asked, until the
    /// app quits.
    fn run(mut self, requests: &mpsc::Receiver<Request>) {
        // Once at the start: the files to watch (kqueue watches each
        // file), and anything changed since the launch read them.
        self.reload();
        loop {
            let again_at = self.confirming.read_again_at();
            match self.watcher.wait(again_at) {
                watch::Woke::Changed => self.reload(),
                watch::Woke::Asked if again_at.is_some_and(|at| at <= Instant::now()) => self.reload(),
                watch::Woke::Asked => {}
                watch::Woke::Stop => return,
            }
            if self.answer(requests).is_err() {
                return;
            }
        }
    }

    /// Do everything asked so far; an error once nothing more can be.
    fn answer(&mut self, requests: &mpsc::Receiver<Request>) -> Result<(), mpsc::TryRecvError> {
        let mut reloaded = false;
        loop {
            match requests.try_recv() {
                Ok(Request::Set { id, key, value }) => {
                    let saved = set(&self.paths.config.join("settings.toml"), &key, &value);
                    if saved.is_ok() {
                        self.reload();
                        reloaded = true;
                    }
                    (self.notify)(Notice::Saved { id, result: saved });
                }
                Ok(Request::Snippets(change)) => {
                    let changed = snippets::change(&self.paths.config, &change);
                    self.show(Notice::SnippetsChanged(changed));
                    reloaded = true;
                }
                Ok(Request::QuickActions(change)) => {
                    let changed = quick_actions::change(&self.paths.config, &change);
                    self.show(Notice::QuickActionsChanged(changed));
                    reloaded = true;
                }
                Ok(Request::AddIcon(path)) => {
                    let added = action_icons::add(&self.paths.config, &path, &self.last.action_icons);
                    self.show(Notice::IconAdded(added));
                    reloaded = true;
                }
                Ok(Request::Reload) if !reloaded => {
                    self.reload();
                    reloaded = true;
                }
                Ok(Request::Reload) => {}
                Err(mpsc::TryRecvError::Empty) => return Ok(()),
                Err(gone @ mpsc::TryRecvError::Disconnected) => return Err(gone),
            }
        }
    }

    /// Say `changed`, after what the folder says now.
    fn show(&mut self, changed: Notice) {
        self.reload();
        (self.notify)(changed);
    }

    fn reload(&mut self) {
        let mut loaded = load(&self.paths, self.platform, &self.last);
        let usage_reports = &mut loaded.settings.usage_reports;
        *usage_reports = self.confirming.applies(*usage_reports, Instant::now());
        self.last = Last::of(&loaded);
        self.watcher.watch_files(&self.paths.config, &loaded);
        (self.notify)(Notice::Loaded(Box::new(loaded)));
    }
}

/// Write `key = value` into the settings file at `path`, as an edit of
/// its text read now.
fn set(path: &Path, key: &str, value: &toml::Value) -> Result<(), String> {
    let text = read(path).map_err(|why| format!("settings.toml: {why}"))?.unwrap_or_default();
    let new = settings::edit(&text, key, value).map_err(|p| format!("settings.toml {p}; fix it by hand first"))?;
    if new == text && path.exists() {
        return Ok(());
    }
    write_atomic(path, new.as_bytes(), NewFile::Usual).map_err(|e| format!("writing settings.toml: {e}"))
}

pub use watch::Waker;

mod action_icons;
mod confirming;
mod files;
mod quick_actions;
mod snippets;
mod themes;

/// The OS's file notifications, and a way to wake the thread.
mod watch;

#[cfg(test)]
mod tests;
