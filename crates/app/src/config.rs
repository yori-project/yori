//! The config folder: `settings.toml`, `keys.toml`, `snippets.toml`,
//! `themes/` and `languages/`, read, watched and written on a thread of its
//! own, so the
//! window never waits on the disk.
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
//!   ([`crate::model::snippets::apply`]); refuses a
//!   file it can't read rather than write over it; and writes a new file
//!   beside it, flushed, then renamed over it (through a link, to the
//!   file it points at), so the file is always whole. The window hears
//!   "saved" only after that. A language file is only ever made, whole,
//!   where there is none or an empty one ([`files::write_where_nothing_is`]).

use crate::language::messages::config as says;
use crate::language::{Languages, Said, Tag, Theirs};
use crate::model::Problem;
use crate::model::keymap::{Keymap, Platform};
use crate::model::settings::{self, Settings};
use crate::model::snippets::{Change, Snippet};
use crate::model::{theme::Theme, theme_choice::ThemeChoice};
use crate::paths::Paths;
use confirming::{CONFIRM_AFTER, Confirming};
use files::{links_to_nothing, read};
use follower::Follower;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// The largest config file read (a settings file is a few hundred bytes).
pub const MAX_FILE: u64 = 1 << 20;
/// The most theme files listed.
pub const MAX_THEMES: usize = 64;
/// The longest theme name shown, in characters.
pub const MAX_THEME_NAME: usize = 64;
/// How long changes must stop before the folder is read again.
pub const SETTLE: Duration = Duration::from_millis(40);
/// The folders in the config folder that hold files of the person's.
const FOLDERS: [&str; 2] = ["themes", languages::FOLDER];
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
    /// The person's language files.
    pub language_files: Vec<LanguageFile>,
    /// The language the settings choose.
    pub languages: Arc<Languages>,
    /// The snippets, in their file's order.
    pub snippets: Vec<Snippet>,
    /// What's wrong in the files, each with its file and line.
    pub problems: Vec<Said>,
}

/// What applied before a read: what a file that can't be read now keeps.
#[derive(Debug, Clone, Default)]
pub struct Last {
    /// The settings.
    pub settings: Settings,
    /// The language files.
    pub language_files: Vec<LanguageFile>,
    /// The snippets.
    pub snippets: Vec<Snippet>,
}

impl Loaded {
    /// What the next read keeps of this one.
    pub fn last(&self) -> Last {
        Last {
            settings: self.settings.clone(),
            language_files: self.language_files.clone(),
            snippets: self.snippets.clone(),
        }
    }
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
        result: Result<(), Said>,
    },
    /// The change to the snippets asked of [`Config::change_snippets`]: done,
    /// or why not (then nothing changed). After the [`Notice::Loaded`] that
    /// shows it.
    SnippetsChanged(Result<(), Said>),
    /// The file asked for with [`Config::language_file`]: where it is, or why
    /// it couldn't be made. After the [`Notice::Loaded`] that has read it.
    LanguageFile(Result<PathBuf, Said>),
}

enum Request {
    Snippets(Change),
    LanguageFile(Tag),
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
    let settings_text = read(&paths.config.join("settings.toml"));
    let settings = match &settings_text {
        Ok(Some(text)) => {
            let (settings, p, _) = Settings::parse_over(text, &last.settings);
            problems.extend(p.into_iter().map(|p| p.of("settings.toml")));
            settings
        }
        Ok(None) if links_to_nothing(&paths.config.join("settings.toml")) => {
            problems.push(says::of_file(Theirs::path("settings.toml"), says::link_to_nothing()).into());
            Settings::default().of_an_unread_file()
        }
        Ok(None) => Settings::default(),
        Err(why) => {
            problems.push(says::of_file(Theirs::path("settings.toml"), why.clone()).into());
            last.settings.of_an_unread_file()
        }
    };
    let mut keymap = Keymap::defaults(platform);
    match read(&paths.config.join("keys.toml")) {
        Ok(Some(text)) => problems.extend(keymap.apply(&text).into_iter().map(|p| p.of("keys.toml"))),
        Ok(None) => {}
        Err(why) => problems.push(says::of_file(Theirs::path("keys.toml"), why).into()),
    }
    let snippets = snippets::load(&paths.config, &last.snippets, &mut problems);
    let themes = themes(&paths.config.join("themes"), &mut problems);
    let language_files = languages::files(&paths.config.join(languages::FOLDER), &last.language_files, &mut problems);
    let settings_text = settings_text.ok().flatten();
    let languages = languages::choose(&settings.language, &language_files, settings_text.as_deref(), &mut problems);
    Loaded { settings, keymap, themes, language_files, languages: Arc::new(languages), snippets, problems }
}

/// The theme files of `dir`, by name, at most [`MAX_THEMES`].
fn themes(dir: &Path, problems: &mut Vec<Said>) -> Vec<UserTheme> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| n.ends_with(".toml") && !n.starts_with('.'))
        .take(4 * MAX_THEMES)
        .collect();
    names.sort();
    if names.len() > MAX_THEMES {
        problems.push(says::of_file(Theirs::path("themes/"), says::too_many_files(Theirs::number(MAX_THEMES))).into());
        names.truncate(MAX_THEMES);
    }
    let mut out = Vec::new();
    for name in names {
        let id = name.trim_end_matches(".toml").to_string();
        if matches!(id.as_str(), "dark" | "light" | "system")
            || ThemeChoice::parse(&id) != Some(ThemeChoice::Named(id.clone()))
        {
            problems.push(
                says::of_file(Theirs::path(format!("themes/{name}")), says::theme_name_taken(Theirs::name(id))).into(),
            );
            continue;
        }
        match read(&dir.join(&name)) {
            Ok(Some(text)) => {
                let (mut theme, p) = Theme::from_file(&text);
                if theme.name.trim().is_empty() || theme.name == Theme::dark().name {
                    theme.name = id.clone();
                }
                // A name is a line of the form and of Jump anywhere: short, one line.
                theme.name = theme.name.chars().filter(|c| !c.is_control()).take(MAX_THEME_NAME).collect();
                out.push(UserTheme { id, theme, problems: p });
            }
            Ok(None) => {}
            Err(why) => problems.push(says::of_file(Theirs::path(format!("themes/{name}")), why).into()),
        }
    }
    out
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
        for folder in FOLDERS {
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
    pub fn set(&self, key: &str, value: toml::Value) -> Result<u64, Said> {
        let id = self.next.get();
        self.requests.try_send(Request::Set { id, key: key.into(), value }).map_err(|_| says::too_many_changes())?;
        self.next.set(id + 1);
        self.waker.wake();
        Ok(id)
    }

    /// Make `change` in `snippets.toml`; [`Notice::SnippetsChanged`] says
    /// how it went. Refused at once only when too many writes are waiting.
    pub fn change_snippets(&self, change: Change) -> Result<(), Said> {
        self.requests.try_send(Request::Snippets(change)).map_err(|_| says::too_many_changes())?;
        self.waker.wake();
        Ok(())
    }

    /// Have a file for `tag` in `languages/` to edit, made if there is none;
    /// [`Notice::LanguageFile`] says where. Refused at once only when too many
    /// writes are waiting.
    pub fn language_file(&self, tag: Tag) -> Result<(), Said> {
        self.requests.try_send(Request::LanguageFile(tag)).map_err(|_| says::too_many_changes())?;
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

/// Write `key = value` into the settings file at `path`, as an edit of
/// its text read now.
fn set(path: &Path, key: &str, value: &toml::Value) -> Result<(), Said> {
    let text = read(path).map_err(|why| says::of_file(Theirs::path("settings.toml"), why))?.unwrap_or_default();
    let new = settings::edit(&text, key, value).map_err(|p| says::fix_first(p.of("settings.toml")))?;
    if new == text && path.exists() {
        return Ok(());
    }
    write_atomic(path, new.as_bytes(), NewFile::Usual)
        .map_err(|e| says::cant_write(Theirs::path("settings.toml"), Theirs::error(e)).into())
}

pub(crate) use files::{NewFile, write_atomic};
pub use languages::LanguageFile;
pub use watch::Waker;

mod confirming;
mod files;
mod follower;
mod languages;
mod snippets;

/// The OS's file notifications, and a way to wake the thread.
mod watch;

#[cfg(test)]
mod tests;
