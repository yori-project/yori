//! The config folder: `settings.toml`, `keys.toml`, `themes/` and
//! `languages/`, read, watched and written on a thread of its own, so the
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
//!   afresh, changing only the one line ([`settings::edit`]); refuses a
//!   file it can't read rather than write over it; and writes a new file
//!   beside it, flushed, then renamed over it (through a link, to the
//!   file it points at), so the file is always whole. The window hears
//!   "saved" only after that.

use crate::language::messages::config as says;
use crate::language::{Languages, Said, Theirs};
use crate::model::Problem;
use crate::model::keymap::{Keymap, Platform};
use crate::model::settings::{self, Settings};
use crate::model::{theme::Theme, theme_choice::ThemeChoice};
use crate::paths::Paths;
use std::io::{Read as _, Write as _};
use std::ops::ControlFlow;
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
}

impl Loaded {
    /// What the next read keeps of this one.
    pub fn last(&self) -> Last {
        Last { settings: self.settings.clone(), language_files: self.language_files.clone() }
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
}

enum Request {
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
        Ok(None) => Settings::default(),
        Err(why) => {
            problems.push(says::of_file(Theirs::path("settings.toml"), why.clone()).into());
            last.settings.clone()
        }
    };
    let mut keymap = Keymap::defaults(platform);
    match read(&paths.config.join("keys.toml")) {
        Ok(Some(text)) => problems.extend(keymap.apply(&text).into_iter().map(|p| p.of("keys.toml"))),
        Ok(None) => {}
        Err(why) => problems.push(says::of_file(Theirs::path("keys.toml"), why).into()),
    }
    let themes = themes(&paths.config.join("themes"), &mut problems);
    let language_files = languages::files(&paths.config.join(languages::FOLDER), &last.language_files, &mut problems);
    let settings_text = settings_text.ok().flatten();
    let languages = languages::choose(&settings.language, &language_files, settings_text.as_deref(), &mut problems);
    Loaded { settings, keymap, themes, language_files, languages: Arc::new(languages), problems }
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

/// A config file's text: `None` when there isn't one; an error when it
/// isn't a regular file (a FIFO, a device, a folder: never waited on),
/// can't be read, is over [`MAX_FILE`] or isn't UTF-8. Never blocks: it
/// opens without waiting, and refuses anything but a regular file before
/// reading a byte.
fn read(path: &Path) -> Result<Option<String>, Said> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    let file = match options.open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(says::cant_read(Theirs::error(e)).into()),
    };
    // Of what was opened, so nothing can swap it for a FIFO in between.
    match file.metadata() {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Err(says::not_a_file().into()),
        Err(e) => return Err(says::cant_read(Theirs::error(e)).into()),
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes).map_err(|e| says::cant_read(Theirs::error(e)))?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(says::too_big(Theirs::number(MAX_FILE >> 10)).into());
    }
    String::from_utf8(bytes).map(Some).map_err(|_| says::not_utf8().into())
}

/// Write `bytes` to `path` whole or not at all: to a new file beside it,
/// flushed to disk, then renamed over it. Through a link, the file it
/// points at is replaced, so the link stays. A file already there keeps
/// its permissions.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let target = match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(path)?,
        _ => path.to_path_buf(),
    };
    let dir = target.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir)?;
    let name = target.file_name().and_then(|n| n.to_str()).unwrap_or("settings.toml");
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = (|| {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        if let Ok(old) = std::fs::metadata(&target) {
            file.set_permissions(old.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&temp, &target)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written?;
    // The rename itself, on disk too (best effort: not every system can).
    if let Ok(d) = std::fs::File::open(&dir) {
        let _ = d.sync_all();
    }
    Ok(())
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
        // The folders exist, so they can be watched (and written to later).
        for folder in FOLDERS {
            let _ = std::fs::create_dir_all(paths.config.join(folder));
        }
        let (requests, rx) = mpsc::sync_channel(QUEUE);
        let watcher = watch::Watcher::new(&paths.config)?;
        let waker = watcher.waker();
        let thread = std::thread::Builder::new().name("yori-app-config".into()).spawn(move || {
            let mut reader = Reader { paths, platform, last, watcher, notify };
            // Once at the start: the files to watch (kqueue watches each
            // file), and anything changed since the launch read them.
            reader.reload();
            loop {
                match reader.watcher.wait() {
                    watch::Woke::Changed => reader.reload(),
                    watch::Woke::Asked => {}
                    watch::Woke::Stop => return,
                }
                if reader.answer(&rx).is_break() {
                    return;
                }
            }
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

    /// Read the folder again (the window gained focus).
    pub fn reload(&self) {
        if self.requests.try_send(Request::Reload).is_ok() {
            self.waker.wake();
        }
    }
}

/// What the thread works with.
struct Reader<N> {
    paths: Paths,
    platform: Platform,
    last: Last,
    watcher: watch::Watcher,
    notify: N,
}

impl<N: Fn(Notice)> Reader<N> {
    /// Read the folder again and tell the window.
    fn reload(&mut self) {
        let loaded = load(&self.paths, self.platform, &self.last);
        self.last = loaded.last();
        self.watcher.watch_files(&self.paths.config, &loaded);
        (self.notify)(Notice::Loaded(Box::new(loaded)));
    }

    /// Do everything the window has asked for, reading again at most once
    /// for however many times it asked to. Breaks once the window is gone.
    fn answer(&mut self, requests: &mpsc::Receiver<Request>) -> ControlFlow<()> {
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
                Ok(Request::Reload) if !reloaded => {
                    self.reload();
                    reloaded = true;
                }
                Ok(Request::Reload) => {}
                Err(mpsc::TryRecvError::Empty) => return ControlFlow::Continue(()),
                Err(mpsc::TryRecvError::Disconnected) => return ControlFlow::Break(()),
            }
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
    write_atomic(path, new.as_bytes())
        .map_err(|e| says::cant_write(Theirs::path("settings.toml"), Theirs::error(e)).into())
}

pub use languages::LanguageFile;
pub use watch::Waker;

mod languages;

/// The OS's file notifications, and a way to wake the thread.
mod watch;

#[cfg(test)]
mod tests;
