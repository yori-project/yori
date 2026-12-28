//! The agent catalog (client.md, "Program icons and the
//! agent catalog"): the programs Yori knows, read from a data file
//! (`catalog/catalog.toml`, shipped inside the app) so that a new entry is
//! data, never code (M10 lets people add their own).
//!
//! - **Recognising** a program: the daemon reports each terminal's
//!   foreground program by name (and an interpreter's script); an
//!   entry whose `match` lists that name is the program (the script first).
//! - **Detecting** what's installed on a machine: one exec there, through
//!   its login shell so its `PATH` applies, looking each `detect` name up
//!   with `command -v`, once per machine and again when the window
//!   gains focus an hour or more after the last look ([`Installs`]).
//! - **Starting** one: its `start` argv with the path detection found,
//!   through that machine's login shell ([`start_argv`]); an agent's with
//!   a conversation, new or resumed, when its entry has both forms
//!   ([`conversation`]), and on a first prompt when its entry takes one
//!   ([`prompt`]). Nothing in the catalog ever runs unless
//!   a person picks it.
//! - **Its mark**: its official mark, for an entry whose `icon` names an
//!   SVG file within the bounds a mark is held to (D24 as changed 2026-11-10), drawn
//!   by [`super::icon`]; otherwise our own: its letters on a rounded square in
//!   its own colours, dulled in the pane bar ([`Mark`]).
//! - **An editor on another machine**: its `remote` argv,
//!   run on this machine as `start` is, with the machine's SSH address,
//!   its port and the folder there each put in one argument
//!   ([`remote_argv`]).
//!
//! `YORI_TEST_CATALOG`, which only the scenario harness sets, names a file
//! of more entries (the stand-in agent), added after the shipped ones.

pub mod conversation;
mod installs;
mod look;
mod mark;
mod matching;
mod parse;
mod problem;
pub mod prompt;
mod start;

#[cfg(test)]
use parse::check_remote;
pub use parse::{AgentSettings, Instructions, agent_instructions, agent_settings, parse};

pub use installs::Installs;
pub use look::{Installed, look_exec, parse_look};
pub use mark::{Mark, dull};
pub(in crate::model) use parse::is_name;
pub use problem::Problem;
#[cfg(test)]
pub(crate) use start::{FISH_RUN, POSIX_RUN};
pub use start::{NoRemote, command_argv, is_shell, quick_command_argv, remote_argv, shell_command_argv, start_argv};

use serde::Deserialize;
use std::path::Path;
use std::time::Duration;
use yori_client::Program;

/// The shipped catalog.
pub const SHIPPED: &str = include_str!("../../catalog/catalog.toml");
/// The environment variable naming the test catalog (the harness's only).
pub const TEST_CATALOG: &str = "YORI_TEST_CATALOG";

/// The test catalog [`TEST_CATALOG`]'s value names, read only by a build
/// with the scenario harness's `harness` feature: the shipped app
/// (`just install`, which builds `-p yori-app` alone) never reads it.
pub fn test_catalog(value: Option<std::ffi::OsString>) -> Option<std::path::PathBuf> {
    if cfg!(feature = "harness") { value.filter(|v| !v.is_empty()).map(std::path::PathBuf::from) } else { None }
}
/// How long a machine's last look at what's installed stands: the window
/// gaining focus after this looks again.
pub const LOOK_AGAIN: Duration = Duration::from_secs(60 * 60);
/// How long a look may take before its machine's daemon ends it.
pub const LOOK_TIMEOUT: Duration = Duration::from_secs(10);
/// The most entries a catalog may have (shipped and test together).
pub const MAX_ENTRIES: usize = 256;
/// The most agents the new-tab menu numbers (1–9).
pub const NUMBERED: usize = 9;

/// What kind of program an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// An agent: the agents section, the new-tab menu, a pin's agent button.
    Agent,
    /// An editor: a pin's editor button.
    Editor,
    /// A runtime or CLI tool recognised for its mark only: never
    /// probed by `command -v`, never started from the catalog, never listed as
    /// an agent.
    Tool,
}

/// One program the catalog knows.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Stable, lower case.
    pub id: String,
    /// As the UI names it.
    pub name: String,
    /// Agent, editor or tool.
    pub kind: Kind,
    /// The foreground program names that are this program.
    pub matches: Vec<String>,
    /// Lowercase script file extensions (no leading `.`) that match this
    /// program when an interpreter runs a script.
    pub match_exts: Vec<String>,
    /// The command name `command -v` looks for (`None` for tools).
    pub detect: Option<String>,
    /// Its argv: the first word is replaced by the path detection found;
    /// `{folder}` by the folder (an editor's). Empty for tools.
    pub start: Vec<String>,
    /// Our own mark.
    pub mark: Mark,
    /// Its official mark's file in `assets/icons/` (D24 as changed
    /// 2026-11-10), its source in `SOURCES.md`.
    pub icon: Option<String>,
    /// An editor's argv for a folder on another machine,
    /// run on this machine: the first word is replaced by the path
    /// detection found here; `{ssh}` by the machine's SSH address, `{port}`
    /// by its port (an argument with `{port}` is left out when it has
    /// none, so it holds neither of the others) and `{folder}` by the
    /// absolute folder there, each within its own
    /// argument, never split. `None`: it opens this machine's folders only.
    pub remote: Option<Vec<String>>,
    /// An agent's forms to start it with a conversation of Yori's id and
    /// to resume that: both, or `None`, starting it as
    /// ever with no Resume.
    pub conversation: Option<conversation::Forms>,
    /// How an agent takes its first prompt as it starts: `None`, it can't be
    /// started on one.
    pub prompt: Option<prompt::Form>,
}

impl Entry {
    /// Whether this entry has a mark Yori can draw on a terminal (pane bar,
    /// tab strip, sidebar row): agents and editors fall back to our own mark;
    /// a tool without a loaded icon falls back to `>_` so it never draws the
    /// agent spark.
    pub fn has_terminal_mark(&self) -> bool {
        self.kind != Kind::Tool || self.mark.icon.is_some()
    }
}

/// The programs Yori knows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Catalog {
    entries: Vec<Entry>,
}

impl Catalog {
    /// A catalog of exactly `entries`, refusing two with one id (the first
    /// one's kept) and past [`MAX_ENTRIES`], each `icon` read from the
    /// files bundled in the app ([`super::icon::BUNDLED`]).
    pub fn of(entries: Vec<Entry>) -> (Catalog, Vec<Problem>) {
        Catalog::with_icons(entries, super::icon::bundled)
    }

    /// [`Catalog::of`], each entry's `icon` file found by `find`. One that
    /// isn't there or isn't within the bounds isn't drawn:
    /// its entry keeps our own mark, and the problems say why.
    pub fn with_icons<'a>(entries: Vec<Entry>, find: impl Fn(&str) -> Option<&'a [u8]>) -> (Catalog, Vec<Problem>) {
        let mut out: Vec<Entry> = Vec::new();
        let mut problems = Vec::new();
        for mut e in entries {
            if out.len() == MAX_ENTRIES {
                problems.push(Problem::TooMany { id: e.id });
                continue;
            } else if out.iter().any(|o| o.id == e.id) {
                problems.push(Problem::Twice { id: e.id });
                continue;
            }
            if let Some(file) = &e.icon {
                let icon = find(file)
                    .ok_or_else(|| "it isn't in the app".to_string())
                    .and_then(|bytes| super::icon::Icon::parse(file, bytes));
                match icon {
                    Ok(icon) => e.mark.icon = Some(icon),
                    Err(why) => problems.push(Problem::Icon { id: e.id.clone(), file: file.clone(), why }),
                }
            }
            out.push(e);
        }
        (Catalog { entries: out }, problems)
    }

    /// The shipped catalog (checked by the catalog test, so never empty).
    pub fn shipped() -> Catalog {
        Catalog::of(parse(SHIPPED).unwrap_or_default()).0
    }

    /// The shipped catalog, and the test catalog's entries after it when
    /// `test` names one; what's wrong with that file, if anything.
    pub fn load(test: Option<&Path>) -> (Catalog, Vec<Problem>) {
        let mut entries = parse(SHIPPED).unwrap_or_default();
        let mut problems = Vec::new();
        if let Some(path) = test {
            match std::fs::read_to_string(path) {
                Ok(text) => match parse(&text) {
                    Ok(more) => entries.extend(more),
                    Err(e) => problems.push(Problem::File { path: path.to_path_buf(), why: e.to_string() }),
                },
                Err(e) => problems.push(Problem::File { path: path.to_path_buf(), why: e.to_string() }),
            }
        }
        let (catalog, more) = Catalog::of(entries);
        problems.extend(more);
        (catalog, problems)
    }

    /// Every entry, in catalog order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The entry with this id.
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// The entry a foreground program is: exact script, script extension,
    /// exact name, then version-stripped name.
    pub fn find(&self, program: &Program) -> Option<&Entry> {
        matching::find(&self.entries, program)
    }

    /// Whether a listening process matches an agent harness (`kind = "agent"`)
    /// in the catalog.
    pub fn is_agent_program(&self, program: &Program) -> bool {
        self.find(program).is_some_and(|entry| entry.kind == Kind::Agent)
    }

    /// The agents, in catalog order.
    pub fn agents(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.kind == Kind::Agent)
    }

    /// The editors, in catalog order.
    pub fn editors(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.kind == Kind::Editor)
    }

    /// The tools, in catalog order.
    pub fn tools(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.kind == Kind::Tool)
    }
}

#[cfg(test)]
mod tests;
