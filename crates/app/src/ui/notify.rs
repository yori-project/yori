//! Agents' notifications on the desktop: one
//! backend per platform, here and nowhere else. The model decides what is
//! shown and withdrawn ([`crate::model::workspace::NoteOp`]); this shows
//! it, and says when the person clicks one or it goes without the app.
//!
//! - **macOS**: the system's user-notification framework, through
//!   objc2's crate for it. Only an app bundle may use it (`Yori.app`): run
//!   any other way (`cargo run`), there are none, said once. Permission is
//!   asked the first time one would show, never at launch; refused, none
//!   show (the sounds and marks still do), said once. Each by its number,
//!   so the same number replaces it and it can be withdrawn; a click comes
//!   back through the delegate.
//! - **Linux**: `notify-send` when it is on `PATH`, waited on in a
//!   thread of its own, one a notification and at most one a terminal:
//!   `--app-name=Yori`, a default action (`Open`), `--print-id` (its id
//!   kept, so the next for that terminal replaces it, `--replace-id`), and
//!   `--activation-token-fd`, whose token raises the window on Wayland.
//!   Withdrawn by SIGINT, which `notify-send` 0.8 answers by closing it; a
//!   replaced one's waiter ends by SIGTERM, which leaves the notification
//!   (now its successor) shown. Not on `PATH`: none, said once.
//! - **A harness build** shows none, as with sounds: the model counts them
//!   (`state`'s `notifications`). Only the command its test names
//!   (`YORI_TEST_NOTIFY_SEND`, a stand-in taking `notify-send`'s options)
//!   is ever run, on any platform, so no test reaches a real notification
//!   server.

use crate::model::workspace::NoteOp;
#[cfg(unix)]
use command::Command;
#[cfg(unix)]
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

/// The harness's stand-in for `notify-send` (only a harness build reads it).
pub const TEST_NOTIFY_SEND: &str = "YORI_TEST_NOTIFY_SEND";

/// What the desktop said of a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// The person clicked notification `id`; `token`, the activation token
    /// that lets the window come forward on Wayland, where one came.
    Clicked {
        /// Which.
        id: u64,
        /// Its activation token.
        token: Option<String>,
    },
    /// Notification `id` went without the app: the person closed it, or it
    /// expired.
    Gone {
        /// Which.
        id: u64,
    },
    /// The desktop gave notification `id` its own id (`notify-send`'s
    /// `--print-id`), by which the next for its terminal replaces it.
    Shown {
        /// Which.
        id: u64,
        /// The desktop's id for it.
        desktop: String,
    },
    /// macOS answered whether the app may show notifications.
    Allowed(bool),
    /// Something to say once in the log.
    Said(String),
}

/// How the desktop is told, as [`choose`] picks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Counted by the model, never shown (a harness build).
    Counted,
    /// A command that takes `notify-send` 0.8's options: `notify-send`
    /// itself, or a harness build's stand-in.
    Command {
        /// The program.
        program: PathBuf,
        /// It is the harness's stand-in.
        stand_in: bool,
    },
    /// macOS's user-notification framework.
    Mac,
    /// None, and why.
    None(String),
}

/// Which way notifications are shown: in a harness build only
/// its stand-in (`stand_in`, an absolute path), else counted; on macOS the
/// system's framework; elsewhere `notify-send` found along `path`.
pub fn choose(harness: bool, stand_in: Option<OsString>, macos: bool, path: Option<OsString>) -> Choice {
    if harness {
        return match stand_in.map(PathBuf::from).filter(|p| p.is_absolute()) {
            Some(program) => Choice::Command { program, stand_in: true },
            None => Choice::Counted,
        };
    }
    if macos {
        return Choice::Mac;
    }
    #[cfg(windows)]
    {
        let _ = path;
        Choice::None("desktop notifications are not enabled on Windows yet".into())
    }
    #[cfg(not(windows))]
    {
        // Only absolute folders: never one relative to wherever the app runs.
        let found = path
            .iter()
            .flat_map(std::env::split_paths)
            .filter(|d| d.is_absolute())
            .map(|d| d.join("notify-send"))
            .find(|p| is_program(p));
        match found {
            Some(program) => Choice::Command { program, stand_in: false },
            None => Choice::None("notify-send isn't installed, so no notification shows".into()),
        }
    }
}

/// A file this user may run.
#[cfg(unix)]
fn is_program(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The window's notifications.
pub struct Notifier {
    backend: Backend,
    /// Problems already said (each once).
    said: BTreeSet<String>,
}

enum Backend {
    Counted,
    #[cfg(unix)]
    Command(Command),
    #[cfg(target_os = "macos")]
    Mac(mac::Center),
    None,
}

impl Notifier {
    /// The platform's way, telling `tell` what the desktop says (from any
    /// thread).
    pub fn new(tell: Arc<dyn Fn(Heard) + Send + Sync>) -> Notifier {
        let choice = choose(
            cfg!(feature = "harness"),
            std::env::var_os(TEST_NOTIFY_SEND),
            cfg!(target_os = "macos"),
            std::env::var_os("PATH"),
        );
        let mut said = BTreeSet::new();
        let backend = match choice {
            Choice::Counted => Backend::Counted,
            #[cfg(unix)]
            Choice::Command { program, stand_in } => {
                Backend::Command(Command { program, stand_in, running: BTreeMap::new(), stuck: BTreeMap::new(), tell })
            }
            #[cfg(not(unix))]
            Choice::Command { .. } => {
                let _ = tell;
                Backend::None
            }
            #[cfg(target_os = "macos")]
            Choice::Mac => match mac::Center::new(tell) {
                Ok(center) => Backend::Mac(center),
                Err(why) => {
                    eprintln!("yori-app: notifications: {why}");
                    said.insert(why);
                    Backend::None
                }
            },
            #[cfg(not(target_os = "macos"))]
            Choice::Mac => Backend::None,
            Choice::None(why) => {
                eprintln!("yori-app: notifications: {why}");
                said.insert(why);
                Backend::None
            }
        };
        Notifier { backend, said }
    }

    /// How notifications are shown, for `state`.
    pub fn shows_with(&self) -> &'static str {
        match &self.backend {
            Backend::Counted => "harness",
            #[cfg(unix)]
            Backend::Command(c) if c.stand_in => "stand-in",
            #[cfg(unix)]
            Backend::Command(_) => "notify-send",
            #[cfg(target_os = "macos")]
            Backend::Mac(_) => "macos",
            Backend::None => "none",
        }
    }

    /// Do what the model asked, in order.
    pub fn apply(&mut self, ops: Vec<NoteOp>) {
        for op in ops {
            let result = match (&mut self.backend, op) {
                #[cfg(unix)]
                (Backend::Command(c), NoteOp::Show { note, replaces }) => c.show(&note, replaces),
                #[cfg(unix)]
                (Backend::Command(c), NoteOp::Withdraw { id }) => {
                    c.withdraw(id);
                    Ok(())
                }
                #[cfg(target_os = "macos")]
                (Backend::Mac(m), NoteOp::Show { note, replaces }) => m.show(&note, replaces),
                #[cfg(target_os = "macos")]
                (Backend::Mac(m), NoteOp::Withdraw { id }) => {
                    m.withdraw(id);
                    Ok(())
                }
                (Backend::Counted | Backend::None, _) => Ok(()),
            };
            if let Err(why) = result {
                self.say(why);
            }
        }
    }

    /// Notification `id` was clicked, or went: nothing of it is kept.
    pub fn forget(&mut self, id: u64) {
        #[cfg(unix)]
        if let Backend::Command(c) = &mut self.backend {
            c.running.remove(&id);
        }
        #[cfg(not(unix))]
        let _ = id;
    }

    /// macOS answered whether notifications may show.
    pub fn allowed(&mut self, allowed: bool) {
        #[cfg(target_os = "macos")]
        if let Backend::Mac(m) = &mut self.backend
            && let Err(why) = m.allowed(allowed)
        {
            self.say(why);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = allowed;
    }

    /// Say `why` in the log, once.
    pub fn say(&mut self, why: String) {
        if self.said.insert(why.clone()) {
            eprintln!("yori-app: notifications: {why}");
        }
    }

    /// The app is quitting: its notifications go with it, since a click
    /// could no longer go to a pane.
    pub fn withdraw_all(&mut self) {
        match &mut self.backend {
            #[cfg(unix)]
            Backend::Command(c) => {
                let ids: Vec<u64> = c.running.keys().copied().collect();
                for id in ids {
                    c.withdraw(id);
                }
            }
            #[cfg(target_os = "macos")]
            Backend::Mac(m) => m.withdraw_all(),
            Backend::Counted | Backend::None => {}
        }
    }
}

/// macOS's user-notification framework.
#[cfg(target_os = "macos")]
mod mac;

/// Bring `window` forward after the person clicked one of its
/// notifications, or opened Yori again: out of being minimised, then raised
/// and focused; on Wayland by the activation token the notification server
/// or the launcher gave (the only way a compositor lets a window come
/// forward; without one the window asks for attention), elsewhere as the
/// window system does.
pub fn raise(window: &winit::window::Window, token: Option<&str>) -> Result<(), String> {
    window.set_minimized(false);
    #[cfg(all(unix, not(target_os = "macos")))]
    let said = match token.map(|token| wayland::activate(window, token)) {
        Some(Ok(true)) => return Ok(()),
        // As the window system does, then, which may do nothing.
        Some(Err(why)) => Err(why),
        Some(Ok(false)) => Ok(()),
        None => {
            wayland::ask_for_attention(window);
            Ok(())
        }
    };
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    let said = {
        let _ = token;
        Ok(())
    };
    window.focus_window();
    said
}

#[cfg(unix)]
mod command;
/// Wayland's activation (`xdg_activation_v1`), on the window's own
/// connection in a queue of our own, as `ui/locks.rs` keeps its keyboard.
#[cfg(all(unix, not(target_os = "macos")))]
mod wayland;

#[cfg(test)]
mod tests;
