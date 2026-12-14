//! Add a machine: a card
//! over the window, opened by "+ Add machine", with one list:
//!
//! - **Waiting nearby:** the machines announcing themselves on this
//!   network, each listed as this machine's daemon finds it and taken off
//!   as it goes: the daemon looks while the card is open and tells (the
//!   client crate's `watch_nearby()`), so
//!   nothing here asks again or waits on a timer. With the card closed,
//!   `connect.pair` and `connect.look-again` look once (`nearby()`, at
//!   most [`NEARBY_WAIT`]). Each has Add,
//!   which runs `pair()` dialing it and shows the code to compare. With
//!   none, what to do on the other machine.
//! - **Your SSH hosts:** `~/.ssh/config`'s `Host` names without wildcards
//!   that no machine here has as its SSH address, each with Add, which
//!   runs `yori connect <host>` in a terminal of its own, its tab behind
//!   the card, and follows it step by step in the card from the events it
//!   writes (`--events <file>`), its questions as buttons that
//!   type `y` or `n` into that terminal.
//! - **Or an address:** the same, for an address typed.
//! - **Not nearby:** a machine anywhere, added by the `y1:` address it
//!   shows, through its relay ([`anywhere`]).
//! - At the foot, this machine's own pairing window ("Let another device
//!   add this one"; for anywhere when it uses a relay) and
//!   **Advanced**: a pasted device key and its address, which this home
//!   dials from then on.
//!
//! The daemon decides everything: who pairs, what is recorded, whether a
//! machine lets this one in (D3); `yori connect` does the install. This
//! only shows what they say and passes on the person's answers. Like the
//! rest of the model it does no I/O: what it wants is a [`ConnectEffect`],
//! and what comes back a [`ConnectNotice`]. Everything another machine
//! says (its name, its address, why it refused, what it runs) is shown
//! through `peer_text`.

pub mod anywhere;
pub mod nearby_row;

mod adding_over_ssh;
mod address;
mod device_key;
mod effect;
mod field;
mod heard;
mod nearby;
mod notice;
mod pairing;
mod plain_why;
mod run;
mod run_event;
mod run_heard;
mod run_step;
pub mod ssh_bootstrap;
mod state_json;

pub use address::{is_host, ssh_hosts};
pub use device_key::Added;
pub use effect::ConnectEffect;
pub use field::FieldId;
pub use heard::Heard;
pub use nearby::{Nearby, NearbyMachine};
pub use notice::ConnectNotice;
pub use pairing::{PairKind, Pairing, Stage};
use plain_why::capital;
pub use plain_why::plain_why;
pub use run::{Asked, Installing, Run, RunEnd};
pub use run_event::{EventLines, RunEvent};
pub use run_step::{RunStep, ShownStep, StepState};
pub use ssh_bootstrap::SshBootstrap;
use std::path::PathBuf;
use std::time::Duration;

/// How long looking for machines nearby may take (at most 5 s).
pub const NEARBY_WAIT: Duration = Duration::from_secs(5);
/// How often a run's events file is read while the run is under way.
pub const FOLLOW_EVERY: Duration = Duration::from_millis(100);
/// The longest line of a run's events file read; a longer one is skipped.
pub const MAX_EVENT_LINE: usize = 64 * 1024;
/// The most machines nearby listed (the daemon's own bound is larger).
pub const MAX_NEARBY: usize = 16;
/// The most machines nearby kept as the daemon tells them (its own
/// bound): those past [`MAX_NEARBY`] are listed as others go.
pub const MAX_NEARBY_KEPT: usize = 64;
/// The most characters a field takes (a device key is 52).
pub const MAX_FIELD: usize = 256;
/// The most hosts read from `~/.ssh/config`.
pub const MAX_SUGGESTIONS: usize = 12;
/// The most of `~/.ssh/config` read for suggestions.
pub const MAX_SSH_CONFIG: u64 = 256 * 1024;
/// The command a machine waiting to be added runs.
pub const PAIR_COMMAND: &str = "yori pair";
/// Why nothing looks nearby while the connection to this machine's daemon
/// is away (the card says "Couldn't look nearby: …").
pub const DAEMON_AWAY: &str = "this machine's daemon isn't answering";
/// The line that turns looking nearby on, in the daemon's config.
pub const LAN_LINE: &str = "lan = true";

/// A stand-in for `yori connect` the card runs instead, while the file it
/// names exists: read only by a build with the scenario harness's
/// `harness` feature (the smoke checks' runs of every step); the shipped
/// app never reads it.
pub const TEST_CONNECT: &str = "YORI_TEST_CONNECT";

/// [`TEST_CONNECT`]'s stand-in, if this is a harness build and it's there.
pub fn test_connect(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    if !cfg!(feature = "harness") {
        return None;
    }
    value.filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_file())
}

/// The card's pages: the list, Advanced's device key, and a machine
/// anywhere's address. A pairing or an SSH run shows over any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Waiting nearby, your SSH hosts, an address.
    List,
    /// A pasted device key, its address and a name.
    Advanced,
    /// Add a machine from anywhere: the `y1:` address it shows.
    Anywhere,
}

impl Page {
    /// Its name in `state`.
    pub fn id(self) -> &'static str {
        match self {
            Page::List => "list",
            Page::Advanced => "advanced",
            Page::Anywhere => "anywhere",
        }
    }
}

/// The card's state. It lives as long as the window, so what was typed
/// and how a pairing or a run went are still there when it opens again.
#[derive(Debug, Clone)]
pub struct Connect {
    /// What the footer says once, as the card closes itself: a pairing or a run
    /// that added a machine.
    pub said: Option<String>,
    /// Whether the card is open over the window.
    pub open: bool,
    /// Which page it shows (under a pairing or a run).
    pub page: Page,
    /// The machines nearby.
    pub nearby: Nearby,
    /// The pairing under way, or the last one, until another starts.
    pub pairing: Option<Pairing>,
    /// What's typed in each field.
    pub fields: std::collections::BTreeMap<FieldId, String>,
    /// The field that has the keyboard, while one has.
    pub editing: Option<FieldId>,
    /// `~/.ssh/config`'s hosts.
    pub hosts: Vec<String>,
    /// The `yori` to run `yori connect` with (`None`: `yori` on the
    /// terminal's `PATH`).
    pub yori: Option<std::path::PathBuf>,
    /// This device's base32 public key (`yori key`), used for remote-only SSH
    /// bootstrap commands.
    pub device_key: Option<String>,
    /// Remote-only SSH bootstrap command step (shown when this device has no
    /// local PTY daemon).
    pub bootstrap: Option<SshBootstrap>,
    /// The SSH run under way, or the last one, until dismissed.
    pub run: Option<Run>,
    /// The last pasted key.
    pub added: Option<Added>,
    /// Why the card's last ask was refused before anything was done.
    pub refused: Option<String>,
    /// What only adding a machine anywhere keeps.
    pub anywhere: anywhere::Anywhere,
    /// Where runs' events files go (the app's own state folder); with
    /// none, `yori connect` runs without `--events` and the card knows
    /// only how its terminal ended.
    pub events_dir: Option<PathBuf>,
    /// What makes this app's events files' names its own (its process).
    pub events_tag: String,
    next: u64,
}

impl Default for Connect {
    fn default() -> Connect {
        Connect {
            said: None,
            open: false,
            page: Page::List,
            nearby: Nearby::default(),
            pairing: None,
            fields: std::collections::BTreeMap::new(),
            editing: None,
            hosts: Vec::new(),
            yori: None,
            device_key: None,
            bootstrap: None,
            run: None,
            added: None,
            refused: None,
            anywhere: anywhere::Anywhere::default(),
            events_dir: None,
            events_tag: std::process::id().to_string(),
            next: 0,
        }
    }
}

impl Connect {
    /// What's typed in `field`.
    pub fn field(&self, field: FieldId) -> &str {
        self.fields.get(&field).map(String::as_str).unwrap_or_default()
    }

    /// A new pairing's or run's id.
    fn fresh(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// The card was opened (or asked for while open): read the
    /// suggestions again and have the daemon watch the machines nearby,
    /// unless the card was open and it does (or is looked at) already. A
    /// card just opened always has it watch: a look asked for while it
    /// was closed (`connect.look-again`) is replaced by the watch.
    pub fn opened(&mut self) -> Vec<ConnectEffect> {
        let was_open = std::mem::replace(&mut self.open, true);
        let mut effects = vec![ConnectEffect::Prepare];
        if !was_open || !self.nearby.looking {
            // A pairing asked for with the card closed waited on a look
            // the watch replaces: the person adds from the list now.
            self.nearby.pair = None;
            self.nearby.looking = true;
            effects.push(ConnectEffect::WatchNearby);
        }
        effects
    }

    /// This machine's daemon is reached (again): a card open with nothing
    /// looking nearby (its watch ended while the daemon couldn't be
    /// asked) has it watch.
    pub fn connected(&mut self) -> Vec<ConnectEffect> {
        if !self.open || self.nearby.looking {
            return Vec::new();
        }
        self.nearby.looking = true;
        vec![ConnectEffect::WatchNearby]
    }

    /// What the footer says, once.
    pub fn take_said(&mut self) -> Option<String> {
        self.said.take()
    }

    /// The card was closed (its ✕, Escape, a click outside). What it shows
    /// is kept for the next time, but the machines the daemon told of
    /// (it tells no more of them, so none is known); looking nearby
    /// stops, and so do this machine's pairing window and a pairing not
    /// yet ended, which only the card can answer. A run goes on in its
    /// terminal.
    pub fn close(&mut self) -> Vec<ConnectEffect> {
        self.open = false;
        self.editing = None;
        self.nearby.looking = false;
        self.nearby.found = None;
        self.nearby.told = false;
        let mut effects = vec![ConnectEffect::StopLooking];
        if let Some(p) = self.pairing.as_ref().filter(|p| !p.is_over()) {
            effects.push(ConnectEffect::Stop { id: p.id });
            self.pairing = None;
        }
        effects
    }

    /// A page of the card: Advanced puts the keyboard in its first field.
    pub fn show_page(&mut self, page: Page) {
        self.page = page;
        self.bootstrap = None;
        self.refused = None;
        self.editing = match page {
            Page::List => None,
            Page::Advanced => Some(FieldId::Key),
            Page::Anywhere => Some(FieldId::AnywhereAddress),
        };
    }

    /// What the card shows now: `run`, `bootstrap`, a step of adding a machine
    /// anywhere ([`anywhere::View`]), `pairing`, `advanced` or `list`.
    pub fn shows(&self) -> &'static str {
        if self.run.is_some() {
            "run"
        } else if self.bootstrap.is_some() {
            "bootstrap"
        } else if let Some(view) = self.anywhere_view() {
            view.id()
        } else if self.pairing.is_some() {
            "pairing"
        } else if self.page == Page::Advanced {
            "advanced"
        } else {
            "list"
        }
    }

    /// Whether the card turns our spinner: a run's step under way, shown.
    pub fn spinning(&self) -> bool {
        self.open && self.run.as_ref().is_some_and(|r| !r.is_over())
    }
}

/// Whether `line`, the last of a terminal's, is ssh asking for a secret:
/// a password or a key's passphrase, ending with `:`.
pub fn asks_secret(line: &str) -> bool {
    let l = line.trim().to_lowercase();
    l.len() < 200 && l.ends_with(':') && (l.contains("password") || l.contains("passphrase"))
}

#[cfg(test)]
mod tests;
